//! Auth endpoints. Google's redirect and callback are browser navigations and
//! stay outside the OpenAPI contract; the JSON endpoints are inside it.

use std::time::{Duration, Instant};

use axum::{
    body::Bytes,
    extract::{RawQuery, State},
    http::{HeaderMap, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use utoipa::ToSchema;

use super::{
    LOGIN_COOKIE, Public, SESSION_COOKIE, attempts, cookie_value,
    google::Refusal,
    sessions,
    sessions::Kind,
    set_cookie,
    signin::{SignInError, sign_in},
};
use crate::{
    error::{ApiError, Problem},
    extract::Json,
    state::AppState,
};

/// Failures of the callback and of the mobile exchange take at least this long.
const FAILURE_FLOOR: Duration = Duration::from_millis(300);
/// Web paths a sign-in may return to. Anything else means `/`. The web app keeps a copy
/// (`apiReturnPaths`, apps/web/src/lib/return-path.ts); its test fails when they differ.
const RETURN_PATHS: [&str; 8] = [
    "/",
    "/library",
    "/library/add",
    "/circle",
    "/meetings",
    "/stats",
    "/profile",
    "/admin",
];

fn return_path(requested: Option<&str>) -> &'static str {
    RETURN_PATHS
        .iter()
        .copied()
        .find(|p| Some(*p) == requested)
        .unwrap_or("/")
}

fn query_pairs(raw: Option<&str>) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.unwrap_or("").as_bytes())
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
pub(crate) async fn google_start(
    _: Public,
    State(state): State<AppState>,
    RawQuery(raw): RawQuery,
) -> Result<Response, ApiError> {
    let requested = query_pairs(raw.as_deref())
        .into_iter()
        .find(|(k, _)| k == "redirect")
        .map(|(_, v)| v);
    let path = return_path(requested.as_deref());

    let attempt = attempts::begin(&state.db, path, state.clock.now()).await?;
    let url = state
        .google
        .authorize_url(&attempt.state, &attempt.nonce, &attempt.challenge);

    let mut res = Redirect::to(url.as_str()).into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        set_cookie(
            &state,
            LOGIN_COOKIE,
            &attempt.cookie_token,
            "/auth/google",
            attempts::TTL.whole_seconds(),
        ),
    );
    Ok(res)
}

// ---- web: callback ----------------------------------------------------------

/// Finish the Google sign-in and redirect back to the web app.
pub(crate) async fn google_callback(
    _: Public,
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Result<Response, ApiError> {
    let started = Instant::now();
    let outcome = callback_inner(&state, &headers, raw.as_deref()).await;
    let clear_login = set_cookie(&state, LOGIN_COOKIE, "", "/auth/google", 0);
    let (location, session) = match outcome {
        Ok((path, session)) => (web_url(&state, &path), Some(session)),
        // Decided before anyone is looked up, so it says nothing about who is
        // invited.
        Err(SignInError::Refused(Refusal::GoogleUnavailable)) => {
            tracing::warn!("web sign-in failed: Google is unavailable");
            (web_url(&state, "/login?error=unavailable"), None)
        }
        Err(SignInError::Refused(reason)) => {
            tracing::warn!(reason = reason.as_str(), "web sign-in refused");
            sleep_until_floor(started).await;
            let error = match reason {
                Refusal::Disabled => "disabled",
                _ => "1",
            };
            (web_url(&state, &format!("/login?error={error}")), None)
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
    raw: Option<&str>,
) -> Result<(String, sessions::NewSession), SignInError> {
    let cookie_token = cookie_value(headers, LOGIN_COOKIE).unwrap_or_default();
    let attempt = attempts::take(&state.db, &cookie_token, state.clock.now()).await?;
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
    let (None, Some(code)) = (param("error"), param("code")) else {
        return Err(SignInError::Refused(Refusal::BadRequest));
    };
    let identity = state
        .google
        .web_identity(code, &attempt.pkce_verifier, &attempt.nonce)
        .await
        .map_err(SignInError::Refused)?;
    let session = sign_in(state, &identity, Kind::Web).await?;
    Ok((attempt.redirect_path, session))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MobileSignIn {
    /// The Google ID token, requested for the web client ID as audience.
    id_token: String,
    /// The nonce the app asked Google to embed; when sent, the token must carry exactly it.
    nonce: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct MobileSession {
    /// Opaque bearer token; send it as `Authorization: Bearer`.
    token: String,
    /// Absolute expiry of the Session (idle expiry can come sooner).
    #[serde(with = "time::serde::rfc3339")]
    expires_at: time::OffsetDateTime,
}

/// Sign in a native app with a Google ID token.
///
/// The token must be issued for the configured audience and carry a verified
/// email of an Admin or an invited User. Every refusal is the same 401 after
/// the same minimum delay, but for the Google account of a disabled User, which
/// is told so.
#[utoipa::path(
    post,
    path = "/auth/google/mobile",
    tag = "auth",
    request_body = MobileSignIn,
    responses(
        (status = 200, description = "A bearer token backed by a new Session", body = MobileSession),
        (status = 401, description = "The token was refused", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "The User is disabled (`user_disabled`)", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Google could not be reached; try again later", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn google_mobile(
    _: Public,
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<MobileSession>, ApiError> {
    let started = Instant::now();
    match mobile_inner(&state, &body).await {
        Ok(s) => Ok(Json(MobileSession {
            token: s.token,
            expires_at: s.expires_at,
        })),
        Err(SignInError::Refused(Refusal::GoogleUnavailable)) => {
            Err(ApiError::Upstream("Google is unavailable".into()))
        }
        Err(SignInError::Refused(reason)) => {
            tracing::warn!(reason = reason.as_str(), "mobile sign-in refused");
            sleep_until_floor(started).await;
            Err(match reason {
                Refusal::Disabled => ApiError::UserDisabled,
                _ => ApiError::Unauthenticated,
            })
        }
        Err(SignInError::Internal(e)) => Err(e),
    }
}

async fn mobile_inner(state: &AppState, body: &[u8]) -> Result<sessions::NewSession, SignInError> {
    // Parsed by hand so a malformed body is refused like any other failure.
    let req: MobileSignIn =
        serde_json::from_slice(body).map_err(|_| SignInError::Refused(Refusal::BadRequest))?;
    let identity = state
        .google
        .mobile_identity(&req.id_token, req.nonce.as_deref())
        .await
        .map_err(SignInError::Refused)?;
    sign_in(state, &identity, Kind::Mobile).await
}

async fn sleep_until_floor(started: Instant) {
    tokio::time::sleep_until((started + FAILURE_FLOOR).into()).await;
}
