//! Authentication and authorization.
//!
//! `access` admits or refuses the caller before a handler runs. Handlers take
//! `AuthUser`, `AdminUser` or the explicit `Public` marker to say what they
//! rely on; one that asks for more than its route's policy checked is refused.

pub(crate) mod attempts;
pub(crate) mod google;
pub(crate) mod routes;
pub mod sessions;
pub(crate) mod signin;

use std::convert::Infallible;

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, header, request::Parts},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{error::ApiError, ids::UserId, state::AppState};

pub(crate) const SESSION_COOKIE: &str = "shelf_session";
pub(crate) const LOGIN_COOKIE: &str = "shelf_login";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Role {
    Admin,
    Member,
}

/// Explicit marker for a route that needs no authentication.
///
/// Taking `Public` is the visible, reviewable way to say "this route is open".
#[derive(Debug, Clone, Copy)]
pub struct Public;

impl<S: Send + Sync> FromRequestParts<S> for Public {
    type Rejection = Infallible;

    #[allow(
        clippy::unused_async_trait_impl,
        reason = "the trait asks for a future"
    )]
    async fn from_request_parts(_: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Public)
    }
}

/// A signed-in User, via the session cookie (web) or a bearer token (mobile).
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: UserId,
    pub role: Role,
    pub session_id: Uuid,
}

/// The User whose Session the request presents.
pub(crate) async fn authenticate(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthUser, ApiError> {
    let token = credential(headers).ok_or(ApiError::Unauthenticated)?;
    sessions::authenticate(state, &token)
        .await?
        .ok_or(ApiError::Unauthenticated)
}

impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = ApiError;

    #[allow(
        clippy::unused_async_trait_impl,
        reason = "the trait asks for a future"
    )]
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        let user = parts.extensions.get::<AuthUser>().cloned();
        user.ok_or_else(|| anyhow::anyhow!("AuthUser taken on a route open to anyone").into())
    }
}

/// A signed-in User who is an Admin. Evidence of the route's `Policy::ADMIN`,
/// which already refused everyone else: taken on a route registered under
/// another policy, it answers 500, so the mismatch shows in the first test
/// that calls the route rather than as a 403 the contract does not list.
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

impl<S: Send + Sync> FromRequestParts<S> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if !crate::access::declared_admin(&parts.extensions) {
            return Err(anyhow::anyhow!(
                "AdminUser taken on a route not registered under Policy::ADMIN"
            )
            .into());
        }
        Ok(AdminUser(user))
    }
}

/// The token of an `Authorization: Bearer` header; the scheme's case does not
/// matter (RFC 9110). The one reading of it, so authentication and the CSRF
/// exemption cannot disagree.
pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// The session token the request presents. A bearer header wins and the
/// cookie is then ignored, so the two transports are never mixed.
fn credential(headers: &HeaderMap) -> Option<String> {
    if headers.contains_key(header::AUTHORIZATION) {
        return bearer_token(headers).map(str::to_string);
    }
    cookie_value(headers, SESSION_COOKIE)
}

pub(crate) fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v.to_string())
}

/// 32 bytes from the OS CSPRNG, base64url.
#[allow(
    clippy::expect_used,
    reason = "no token can be made without the OS CSPRNG"
)]
pub(crate) fn random_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("OS randomness is available");
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// A `Set-Cookie` value: always HttpOnly and SameSite=Lax, Secure on https.
pub(crate) fn set_cookie(
    state: &AppState,
    name: &str,
    value: &str,
    path: &str,
    max_age_secs: i64,
) -> HeaderValue {
    let secure = if state.config.public_api_url.scheme() == "https" {
        "; Secure"
    } else {
        ""
    };
    #[allow(clippy::expect_used, reason = "names, tokens and paths are ASCII")]
    let cookie = HeaderValue::from_str(&format!(
        "{name}={value}; Path={path}; Max-Age={max_age_secs}; HttpOnly; SameSite=Lax{secure}"
    ))
    .expect("cookie values are ASCII");
    cookie
}
