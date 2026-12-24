//! Push notifications: the tokens phones register, one per mobile Session. A
//! token goes when its Session ends (the foreign key cascades). Tokens are
//! never logged and never returned by a route.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    auth::{
        AuthUser,
        sessions::{self, Kind},
    },
    error::{self, ApiError, Problem},
    extract::Json,
    ids::UserId,
    state::AppState,
};

const MAX_CHARS: usize = 255;

/// The two shapes Expo hands out, around a non-empty id.
fn is_expo_token(token: &str) -> bool {
    token.len() <= MAX_CHARS
        && ["ExponentPushToken[", "ExpoPushToken["]
            .iter()
            .filter_map(|prefix| token.strip_prefix(prefix)?.strip_suffix(']'))
            .any(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_graphic()))
}

/// No `Debug`: the token is what reaches someone's phone.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegisterPushToken {
    /// `ExponentPushToken[…]` or `ExpoPushToken[…]`, at most 255 characters.
    token: String,
}

/// Register this phone's Expo push token for the current Session.
///
/// For mobile Sessions, at sign-in and at every app start: it replaces the
/// Session's token. A token registered by another Session, of this User or
/// another, moves to this one. It goes when the Session ends.
#[utoipa::path(
    put,
    path = "/me/push-token",
    operation_id = "register_push_token",
    tag = "push",
    request_body = RegisterPushToken,
    responses(
        (status = 204, description = "Registered"),
        (status = 403, description = "A web Session (`mobile_session_required`), or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another Session registered the same token at the same time", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an Expo push token of at most 255 characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn register_push_token(
    user: AuthUser,
    State(state): State<AppState>,
    Json(body): Json<RegisterPushToken>,
) -> Result<StatusCode, ApiError> {
    if !is_expo_token(&body.token) {
        return Err(ApiError::Validation(format!(
            "token must be ExponentPushToken[…] or ExpoPushToken[…], at most {MAX_CHARS} characters."
        )));
    }
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    // Locked, so that a logout cannot remove the Session under the insert.
    let kind = sqlx::query_scalar!(
        r#"SELECT kind AS "kind: Kind" FROM sessions WHERE id = $1 FOR KEY SHARE"#,
        user.session_id,
    )
    .fetch_optional(&mut *tx)
    .await?;
    match kind {
        Some(Kind::Mobile) => {}
        Some(Kind::Web) => return Err(ApiError::MobileSessionRequired),
        None => return Err(ApiError::Unauthenticated),
    }
    sqlx::query!(
        "DELETE FROM push_tokens WHERE token = $1 AND session_id <> $2",
        body.token,
        user.session_id,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO push_tokens (session_id, token, created_at, updated_at)
         VALUES ($1, $2, $3, $3)
         ON CONFLICT (session_id)
         DO UPDATE SET token = excluded.token, updated_at = excluded.updated_at",
        user.session_id,
        body.token,
        now,
    )
    .execute(&mut *tx)
    .await
    .map_err(error::taken(
        "push_tokens_token_key",
        "Another Session is registering this token.",
    ))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A phone to push to.
pub struct Recipient {
    pub user_id: UserId,
    pub token: String,
}

/// Written by hand: never the token.
impl std::fmt::Debug for Recipient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recipient")
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

/// The phones of `users`: the tokens of their Sessions that are still live. An
/// expired Session not yet swept gives none.
pub async fn recipients(state: &AppState, users: &[UserId]) -> Result<Vec<Recipient>, ApiError> {
    let ids: Vec<_> = users.iter().map(|id| id.get()).collect();
    let (used_after, created_after) = sessions::live_after(state.clock.now());
    let rows = sqlx::query!(
        "SELECT s.user_id, p.token
         FROM push_tokens p JOIN sessions s ON s.id = p.session_id
         WHERE s.user_id = ANY($1) AND s.last_used_at > $2 AND s.created_at > $3",
        &ids,
        used_after,
        created_after,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Recipient {
            user_id: r.user_id.into(),
            token: r.token,
        })
        .collect())
}
