//! Auth endpoints. Google's redirect and callback are browser navigations and
//! stay outside the OpenAPI contract; the JSON endpoints are inside it.

use std::time::{Duration, Instant};

use axum::{
    Json,
    body::Bytes,
    extract::{RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use time::{Duration as TimeDuration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    AuthUser, LOGIN_COOKIE, Public, Role, SESSION_COOKIE, cookie_value,
    google::{self, Refusal},
    hash_token, random_token, sessions,
    sessions::{Kind, internal},
    set_cookie,
    signin::{SignInError, sign_in},
};
use crate::{error::ApiError, openapi::Problem, state::AppState};

/// Failures of the mobile and callback endpoints take at least this long.
const FAILURE_FLOOR: Duration = Duration::from_millis(300);
const ATTEMPT_TTL_MINUTES: i64 = 10;
const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
/// Web paths a sign-in may return to. Anything else means `/`.
const RETURN_PATHS: [&str; 5] = ["/", "/library", "/libraries", "/admin", "/settings"];

fn return_path(requested: Option<&str>) -> &'static str {
    RETURN_PATHS
        .iter()
        .copied()
        .find(|p| Some(*p) == requested)
        .unwrap_or("/")
}

fn query_pairs(raw: &Option<String>) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.as_deref().unwrap_or("").as_bytes())
        .into_owned()
        .collect()
}

fn web_url(state: &AppState, path: &str) -> String {
    format!(
        "{}{path}",
        state.config.web_origin.origin().ascii_serialization()
    )
}

// ---- web: start -------------------------------------------------------------

/// Begin a Google sign-in: create a single-use Login attempt and redirect.
pub async fn google_start(
    _: Public,
    State(state): State<AppState>,
    RawQuery(raw): RawQuery,
) -> Result<Response, ApiError> {
    let requested = query_pairs(&raw)
        .into_iter()
        .find(|(k, _)| k == "redirect")
        .map(|(_, v)| v);
    let path = return_path(requested.as_deref());

    let cookie_token = random_token();
    let (oauth_state, nonce, verifier) = (random_token(), random_token(), random_token());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let now = state.clock.now();
    sqlx::query!(
        "INSERT INTO login_attempts
            (id, token_hash, state, nonce, pkce_verifier, redirect_path, created_at, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        Uuid::now_v7(),
        hash_token(&cookie_token),
        oauth_state,
        nonce,
        verifier,
        path,
        now,
        now + TimeDuration::minutes(ATTEMPT_TTL_MINUTES),
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    let redirect_uri = state
        .config
        .public_api_url
        .join("auth/google/callback")
        .map_err(|e| ApiError::Internal(format!("redirect uri: {e}")))?;
    let mut url = url::Url::parse(GOOGLE_AUTH_URL).expect("static URL");
    url.query_pairs_mut()
        .append_pair("client_id", &state.config.google_client_id)
        .append_pair("redirect_uri", redirect_uri.as_str())
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", &oauth_state)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");

    let mut res = Redirect::to(url.as_str()).into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        set_cookie(
            &state,
            LOGIN_COOKIE,
            &cookie_token,
            "/auth/google",
            ATTEMPT_TTL_MINUTES * 60,
        ),
    );
    Ok(res)
}

// ---- web: callback ----------------------------------------------------------

struct Attempt {
    state: String,
    nonce: String,
    pkce_verifier: String,
    redirect_path: String,
}

/// Consume the Login attempt for this cookie (single use, even on failure).
async fn take_attempt(state: &AppState, headers: &HeaderMap) -> Result<Option<Attempt>, ApiError> {
    let token = cookie_value(headers, LOGIN_COOKIE).unwrap_or_default();
    let row = sqlx::query!(
        "DELETE FROM login_attempts WHERE token_hash = $1 AND expires_at > $2
         RETURNING state, nonce, pkce_verifier, redirect_path",
        hash_token(&token),
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    Ok(row.map(|r| Attempt {
        state: r.state,
        nonce: r.nonce,
        pkce_verifier: r.pkce_verifier,
        redirect_path: r.redirect_path,
    }))
}

/// Finish the Google sign-in and redirect back to the web app.
pub async fn google_callback(
    _: Public,
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Result<Response, ApiError> {
    let started = Instant::now();
    let outcome = callback_inner(&state, &headers, &raw).await;
    let clear_login = set_cookie(&state, LOGIN_COOKIE, "", "/auth/google", 0);
    let (location, session) = match outcome {
        Ok((path, session)) => (web_url(&state, &path), Some(session)),
        Err(SignInError::Refused(reason)) => {
            tracing::warn!(reason = reason.as_str(), "web sign-in refused");
            sleep_until_floor(started).await;
            (web_url(&state, "/login?error=1"), None)
        }
        Err(SignInError::Internal(e)) => return Err(e),
    };
    let mut res = Redirect::to(&location).into_response();
    let h = res.headers_mut();
    if let Some(s) = session {
        let max_age = (s.expires_at - state.clock.now()).whole_seconds();
        h.append(
            header::SET_COOKIE,
            set_cookie(&state, SESSION_COOKIE, &s.token, "/", max_age),
        );
    }
    h.append(header::SET_COOKIE, clear_login);
    Ok(res)
}

async fn callback_inner(
    state: &AppState,
    headers: &HeaderMap,
    raw: &Option<String>,
) -> Result<(String, sessions::NewSession), SignInError> {
    let attempt = take_attempt(state, headers).await?;
    let params = query_pairs(raw);
    let param = |name: &str| {
        params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let attempt = attempt.ok_or(SignInError::Refused(Refusal::NoAttempt))?;
    let got_state = param("state").unwrap_or("");
    if !bool::from(got_state.as_bytes().ct_eq(attempt.state.as_bytes())) {
        return Err(SignInError::Refused(Refusal::StateMismatch));
    }
    let code = match (param("error"), param("code")) {
        (None, Some(code)) => code,
        _ => return Err(SignInError::Refused(Refusal::BadRequest)),
    };
    let id_token = google::exchange_code(state, code, &attempt.pkce_verifier)
        .await
        .map_err(SignInError::Refused)?;
    let identity = google::verify_id_token(
        state,
        &id_token,
        &[state.config.google_client_id.as_str()],
        Some(&attempt.nonce),
    )
    .await
    .map_err(SignInError::Refused)?;
    let session = sign_in(state, &identity, Kind::Web).await?;
    Ok((attempt.redirect_path, session))
}

async fn sleep_until_floor(started: Instant) {
    tokio::time::sleep_until((started + FAILURE_FLOOR).into()).await;
}

// ---- mobile -----------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct MobileLoginRequest {
    /// The Google ID token the app obtained natively.
    id_token: String,
    /// Nonce the app put into the Google request, if it did; checked when given.
    nonce: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MobileLoginResponse {
    /// Opaque bearer token; send as `Authorization: Bearer <token>`.
    token: String,
    /// Absolute expiry (RFC 3339 UTC); the token also expires after 30 idle days.
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Exchange a Google ID token for a bearer token.
///
/// Verifies signature, issuer, audience (the web client ID), expiry and a
/// verified email. Every failure returns the same 401 after about 300 ms.
#[utoipa::path(
    post,
    path = "/auth/google/mobile",
    tag = "auth",
    request_body(content = MobileLoginRequest, content_type = "application/json"),
    responses(
        (status = 200, description = "Signed in; the bearer token", body = MobileLoginResponse),
        (status = 401, description = "Sign-in refused (deliberately indistinguishable causes)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many attempts from this IP", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn mobile_login(
    _: Public,
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<MobileLoginResponse>, ApiError> {
    let started = Instant::now();
    let outcome = mobile_inner(&state, &body).await;
    match outcome {
        Ok(s) => Ok(Json(MobileLoginResponse {
            token: s.token,
            expires_at: s.expires_at,
        })),
        Err(SignInError::Refused(reason)) => {
            tracing::warn!(reason = reason.as_str(), "mobile sign-in refused");
            sleep_until_floor(started).await;
            Err(ApiError::Unauthenticated)
        }
        Err(SignInError::Internal(e)) => Err(e),
    }
}

async fn mobile_inner(state: &AppState, body: &[u8]) -> Result<sessions::NewSession, SignInError> {
    let req: MobileLoginRequest =
        serde_json::from_slice(body).map_err(|_| SignInError::Refused(Refusal::BadRequest))?;
    let identity = google::verify_id_token(
        state,
        &req.id_token,
        &[state.config.google_mobile_aud.as_str()],
        req.nonce.as_deref(),
    )
    .await
    .map_err(SignInError::Refused)?;
    sign_in(state, &identity, Kind::Mobile).await
}

// ---- session ----------------------------------------------------------------

/// Log out: revoke the current Session.
///
/// Clears the session cookie when the web cookie was used. Web calls must
/// carry the web `Origin`; bearer calls need none.
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Missing or wrong Origin on a cookie-authenticated call", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many requests from this IP", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logout(user: AuthUser, State(state): State<AppState>) -> Result<Response, ApiError> {
    sessions::revoke(&state, user.session_id).await?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        set_cookie(&state, SESSION_COOKIE, "", "/", 0),
    );
    Ok(res)
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    id: Uuid,
    email: String,
    /// Chosen by the User; null until they pick one.
    display_name: Option<String>,
    role: Role,
}

/// The signed-in User.
///
/// Works with the session cookie or a bearer token.
#[utoipa::path(
    get,
    path = "/me",
    tag = "auth",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "The signed-in User", body = Me),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn me(user: AuthUser, State(state): State<AppState>) -> Result<Json<Me>, ApiError> {
    let row = sqlx::query!(
        r#"SELECT email::text AS "email!", display_name::text AS display_name
           FROM users WHERE id = $1"#,
        user.id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(Me {
        id: user.id,
        email: row.email,
        display_name: row.display_name,
        role: user.role,
    }))
}
