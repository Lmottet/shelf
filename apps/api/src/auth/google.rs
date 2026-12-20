//! Verifying Google ID tokens (signature via cached JWKS, `iss`, `aud`, `exp`,
//! `email_verified`, optional nonce) and the authorization-code exchange.
//!
//! Uses `jsonwebtoken` rather than `openidconnect`: the same verifier must
//! accept raw mobile ID tokens, and the fallback named in the spec avoids
//! discovery and a heavier OAuth stack. `exp` is checked against the app
//! `Clock`, not the system time.

use std::sync::Arc;

use jsonwebtoken::{Algorithm, DecodingKey, Validation, jwk::JwkSet};
use serde::Deserialize;
use subtle::ConstantTimeEq;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;

use crate::state::AppState;

const ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];
/// Allowed clock skew when checking `exp`.
const LEEWAY_SECS: i64 = 30;
const JWKS_MAX_AGE: Duration = Duration::hours(1);
/// A key id we don't know triggers a refetch, at most this often.
const JWKS_MIN_REFETCH: Duration = Duration::minutes(1);

/// Why a token or exchange was refused. Logged internally, never sent to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    MalformedToken,
    UnknownKey,
    BadSignature,
    WrongIssuerOrAudience,
    Expired,
    NonceMismatch,
    EmailUnverified,
    /// Not the caller's fault: Google did not answer.
    GoogleUnavailable,
    ExchangeFailed,
    StateMismatch,
    NoAttempt,
    NotInvited,
    AdminEmailTaken,
    BadRequest,
}

impl Refusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::MalformedToken => "malformed_token",
            Refusal::UnknownKey => "unknown_key",
            Refusal::BadSignature => "bad_signature",
            Refusal::WrongIssuerOrAudience => "wrong_issuer_or_audience",
            Refusal::Expired => "expired",
            Refusal::NonceMismatch => "nonce_mismatch",
            Refusal::EmailUnverified => "email_unverified",
            Refusal::GoogleUnavailable => "google_unavailable",
            Refusal::ExchangeFailed => "exchange_failed",
            Refusal::StateMismatch => "state_mismatch",
            Refusal::NoAttempt => "no_login_attempt",
            Refusal::NotInvited => "not_invited",
            Refusal::AdminEmailTaken => "admin_email_taken",
            Refusal::BadRequest => "bad_request",
        }
    }
}

/// What we trust after verification.
#[derive(Debug)]
pub struct Identity {
    pub sub: String,
    pub email: String,
    pub name: Option<String>,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    /// Google sends a bool; some tokens carry the string "true".
    email_verified: Option<serde_json::Value>,
    name: Option<String>,
    nonce: Option<String>,
    exp: i64,
}

#[derive(Default)]
struct Cache {
    set: Option<JwkSet>,
    fetched: Option<OffsetDateTime>,
}

#[derive(Clone, Default)]
pub struct JwksCache(Arc<Mutex<Cache>>);

impl std::fmt::Debug for JwksCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JwksCache")
    }
}

impl JwksCache {
    async fn key(&self, state: &AppState, kid: &str) -> Result<DecodingKey, Refusal> {
        let mut cache = self.0.lock().await;
        let now = state.clock.now();
        let age = cache.fetched.map(|at| now - at);
        let mut jwk = find(&cache.set, kid);
        let due = match &jwk {
            Some(_) => age.is_none_or(|a| a >= JWKS_MAX_AGE),
            None => age.is_none_or(|a| a >= JWKS_MIN_REFETCH),
        };
        if due {
            match fetch_jwks(state).await {
                Ok(set) => {
                    cache.set = Some(set);
                    cache.fetched = Some(now);
                    jwk = find(&cache.set, kid);
                }
                // A key we already trust stays good while Google is down.
                Err(e) if jwk.is_none() => return Err(e),
                Err(_) => tracing::warn!("signing keys not refreshed; using the cached ones"),
            }
        }
        let jwk = jwk.ok_or(Refusal::UnknownKey)?;
        DecodingKey::from_jwk(&jwk).map_err(|_| Refusal::UnknownKey)
    }
}

fn find(set: &Option<JwkSet>, kid: &str) -> Option<jsonwebtoken::jwk::Jwk> {
    set.as_ref()?.find(kid).cloned()
}

async fn fetch_jwks(state: &AppState) -> Result<JwkSet, Refusal> {
    let res = state
        .http
        .get(state.config.google_jwks_url.clone())
        .send()
        .await
        .map_err(|_| Refusal::GoogleUnavailable)?;
    if !res.status().is_success() {
        return Err(Refusal::GoogleUnavailable);
    }
    res.json::<JwkSet>()
        .await
        .map_err(|_| Refusal::GoogleUnavailable)
}

/// Verify `token` for one of `audiences`. When `nonce` is given the token must
/// carry exactly that nonce.
pub async fn verify_id_token(
    state: &AppState,
    token: &str,
    audiences: &[&str],
    nonce: Option<&str>,
) -> Result<Identity, Refusal> {
    let header = jsonwebtoken::decode_header(token).map_err(|_| Refusal::MalformedToken)?;
    if header.alg != Algorithm::RS256 {
        return Err(Refusal::MalformedToken);
    }
    let kid = header.kid.ok_or(Refusal::MalformedToken)?;
    let key = state.jwks.key(state, &kid).await?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(audiences);
    validation.set_issuer(&ISSUERS);
    validation.set_required_spec_claims(&["exp", "aud", "iss", "sub"]);
    validation.validate_exp = false; // checked below against the app Clock
    let claims = jsonwebtoken::decode::<Claims>(token, &key, &validation)
        .map_err(|e| {
            use jsonwebtoken::errors::ErrorKind::*;
            match e.kind() {
                InvalidAudience | InvalidIssuer | MissingRequiredClaim(_) => {
                    Refusal::WrongIssuerOrAudience
                }
                InvalidSignature | InvalidRsaKey(_) | InvalidAlgorithm => Refusal::BadSignature,
                _ => Refusal::MalformedToken,
            }
        })?
        .claims;

    if claims.exp + LEEWAY_SECS <= state.clock.now().unix_timestamp() {
        return Err(Refusal::Expired);
    }
    if let Some(expected) = nonce {
        let got = claims.nonce.as_deref().unwrap_or("");
        if !bool::from(got.as_bytes().ct_eq(expected.as_bytes())) {
            return Err(Refusal::NonceMismatch);
        }
    }
    let verified = match &claims.email_verified {
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::String(s)) => s == "true",
        _ => false,
    };
    if !verified {
        return Err(Refusal::EmailUnverified);
    }
    let email = claims
        .email
        .filter(|e| !e.is_empty())
        .ok_or(Refusal::EmailUnverified)?;
    Ok(Identity {
        sub: claims.sub,
        email,
        name: claims.name,
    })
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
}

/// Exchange the authorization code (with the PKCE verifier) for an ID token.
pub async fn exchange_code(
    state: &AppState,
    code: &str,
    pkce_verifier: &str,
) -> Result<String, Refusal> {
    use secrecy::ExposeSecret;
    let redirect_uri = state
        .config
        .public_api_url
        .join("auth/google/callback")
        .map_err(|_| Refusal::ExchangeFailed)?;
    let res = state
        .http
        .post(state.config.google_token_url.clone())
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri.as_str()),
            ("client_id", state.config.google_client_id.as_str()),
            (
                "client_secret",
                state.config.google_client_secret.expose_secret(),
            ),
            ("code_verifier", pkce_verifier),
        ])
        .send()
        .await
        .map_err(|_| Refusal::GoogleUnavailable)?;
    if res.status().is_server_error() {
        return Err(Refusal::GoogleUnavailable);
    }
    if !res.status().is_success() {
        return Err(Refusal::ExchangeFailed);
    }
    Ok(res
        .json::<TokenResponse>()
        .await
        .map_err(|_| Refusal::ExchangeFailed)?
        .id_token)
}
