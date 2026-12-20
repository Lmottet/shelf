//! Sessions: one table for web cookies and mobile bearer tokens. Only the
//! SHA-256 of the token is stored.

use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{AuthUser, Role, hash_token, random_token};
use crate::{error::ApiError, state::AppState};

pub const IDLE_DAYS: i64 = 30;
pub const ABSOLUTE_DAYS: i64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Web,
    Mobile,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Web => "web",
            Kind::Mobile => "mobile",
        }
    }
}

pub struct NewSession {
    /// The only time the raw token exists; hand it to the client.
    pub token: String,
    /// Absolute expiry (idle expiry can come sooner).
    pub expires_at: OffsetDateTime,
}

pub async fn create(state: &AppState, user_id: Uuid, kind: Kind) -> Result<NewSession, ApiError> {
    let now = state.clock.now();
    let token = random_token();
    sqlx::query!(
        "INSERT INTO sessions (id, user_id, token_hash, kind, created_at, last_used_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        Uuid::now_v7(),
        user_id,
        hash_token(&token),
        kind.as_str(),
        now,
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    Ok(NewSession {
        token,
        expires_at: now + Duration::days(ABSOLUTE_DAYS),
    })
}

/// Find the live Session for `token` and slide its idle window.
pub async fn authenticate(state: &AppState, token: &str) -> Result<Option<AuthUser>, ApiError> {
    let now = state.clock.now();
    let row = sqlx::query!(
        r#"UPDATE sessions s SET last_used_at = $2
           FROM users u
           WHERE s.token_hash = $1
             AND u.id = s.user_id
             AND s.last_used_at > $2::timestamptz - make_interval(days => $3)
             AND s.created_at > $2::timestamptz - make_interval(days => $4)
           RETURNING s.id AS "session_id!", u.id AS "user_id!", u.role AS "role!""#,
        hash_token(token),
        now,
        IDLE_DAYS as i32,
        ABSOLUTE_DAYS as i32,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    let Some(row) = row else { return Ok(None) };
    let role = Role::parse(&row.role)
        .ok_or_else(|| ApiError::Internal(format!("unknown role {:?}", row.role)))?;
    Ok(Some(AuthUser {
        id: row.user_id,
        role,
        session_id: row.session_id,
    }))
}

pub async fn revoke(state: &AppState, session_id: Uuid) -> Result<(), ApiError> {
    sqlx::query!("DELETE FROM sessions WHERE id = $1", session_id)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    Ok(())
}

/// Drop expired Sessions and Login attempts; called opportunistically at sign-in.
pub async fn purge_expired(state: &AppState) -> Result<(), ApiError> {
    let now = state.clock.now();
    sqlx::query!(
        "DELETE FROM sessions
         WHERE last_used_at <= $1::timestamptz - make_interval(days => $2)
            OR created_at <= $1::timestamptz - make_interval(days => $3)",
        now,
        IDLE_DAYS as i32,
        ABSOLUTE_DAYS as i32,
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    sqlx::query!("DELETE FROM login_attempts WHERE expires_at <= $1", now)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    Ok(())
}

pub(crate) fn internal(e: sqlx::Error) -> ApiError {
    ApiError::Internal(format!("database: {e}"))
}
