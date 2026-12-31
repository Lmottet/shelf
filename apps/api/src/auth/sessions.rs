//! Sessions: one table for web cookies and mobile bearer tokens. Only the
//! SHA-256 of the token is stored. Everything about a Session is here: starting
//! one, recognising it, listing and ending it.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{AuthUser, Role, SESSION_COOKIE, hash_token, random_token, set_cookie};
use crate::{
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::UserId,
    state::AppState,
};

/// A Session ends after this long unused...
const IDLE: Duration = Duration::days(30);
/// ...and this long after sign-in, however active.
const ABSOLUTE: Duration = Duration::days(180);
/// Recording every use would turn every read into a database write.
const RECORD_USE_EVERY: Duration = Duration::hours(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type, Serialize, ToSchema)]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
#[schema(as = SessionKind)]
pub enum Kind {
    Web,
    Mobile,
}

/// The expiry rule at `now`, for a query on Sessions: a Session is live when
/// its `last_used_at` is after the first and its `created_at` after the second.
pub(crate) fn live_after(now: OffsetDateTime) -> (OffsetDateTime, OffsetDateTime) {
    (now - IDLE, now - ABSOLUTE)
}

pub struct NewSession {
    /// The only time the raw token exists; hand it to the client.
    pub token: String,
    /// Absolute expiry (idle expiry can come sooner).
    pub expires_at: OffsetDateTime,
}

/// Written by hand: the token is a credential.
impl std::fmt::Debug for NewSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewSession")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

pub async fn create(state: &AppState, user_id: UserId, kind: Kind) -> Result<NewSession, ApiError> {
    let mut connection = state.db.acquire().await?;
    Ok(insert(&mut connection, user_id, kind, state.clock.now()).await?)
}

/// [`create`] on the caller's connection.
pub(crate) async fn insert(
    db: &mut PgConnection,
    user_id: UserId,
    kind: Kind,
    now: OffsetDateTime,
) -> Result<NewSession, sqlx::Error> {
    let token = random_token();
    sqlx::query!(
        "INSERT INTO sessions (id, user_id, token_hash, kind, created_at, last_used_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        Uuid::now_v7(),
        user_id.get(),
        hash_token(&token),
        kind as Kind,
        now,
    )
    .execute(db)
    .await?;
    Ok(NewSession {
        token,
        expires_at: now + ABSOLUTE,
    })
}

/// End every Session of a User; their push tokens go with them.
pub(crate) async fn end_all(tx: &mut PgConnection, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM sessions WHERE user_id = $1", user.get())
        .execute(tx)
        .await?;
    Ok(())
}

/// The kind of this Session, which is held until the transaction ends so that
/// no logout removes it meanwhile. None once it is gone.
pub(crate) async fn hold(tx: &mut PgConnection, id: Uuid) -> Result<Option<Kind>, ApiError> {
    let kind = sqlx::query_scalar!(
        r#"SELECT kind AS "kind: Kind" FROM sessions WHERE id = $1 FOR KEY SHARE"#,
        id,
    )
    .fetch_optional(tx)
    .await?;
    Ok(kind)
}

/// Find the live Session for `token` and slide its idle window.
pub(crate) async fn authenticate(
    state: &AppState,
    token: &str,
) -> Result<Option<AuthUser>, ApiError> {
    let now = state.clock.now();
    let row = sqlx::query!(
        r#"SELECT s.id, s.last_used_at, u.id AS user_id, u.role AS "role: Role"
           FROM sessions s JOIN users u ON u.id = s.user_id
           WHERE s.token_hash = $1 AND s.last_used_at > $2 AND s.created_at > $3
             AND u.disabled_at IS NULL"#,
        hash_token(token),
        now - IDLE,
        now - ABSOLUTE,
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else { return Ok(None) };
    if now - row.last_used_at >= RECORD_USE_EVERY {
        sqlx::query!(
            "UPDATE sessions SET last_used_at = $2 WHERE id = $1",
            row.id,
            now
        )
        .execute(&state.db)
        .await?;
    }
    Ok(Some(AuthUser {
        id: row.user_id.into(),
        role: row.role,
        session_id: row.id,
    }))
}

/// Drop expired Sessions and Login attempts; called opportunistically at sign-in.
pub(crate) async fn purge_expired(state: &AppState) -> Result<(), ApiError> {
    let now = state.clock.now();
    sqlx::query!(
        "DELETE FROM sessions WHERE last_used_at <= $1 OR created_at <= $2",
        now - IDLE,
        now - ABSOLUTE,
    )
    .execute(&state.db)
    .await?;
    super::attempts::purge_expired(&state.db, now).await?;
    Ok(())
}

/// 204, clearing the session cookie.
fn signed_out(state: &AppState) -> Response {
    let cleared = set_cookie(state, SESSION_COOKIE, "", "/", 0);
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cleared)]).into_response()
}

/// Log out: revoke the current Session.
///
/// Clears the session cookie when the web cookie was used. Web calls must
/// carry the web `Origin`; bearer calls need none.
#[utoipa::path(
    post,
    path = "/auth/logout",
    tag = "auth",
    responses(
        (status = 204, description = "Session revoked"),
    )
)]
pub(crate) async fn logout(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    sqlx::query!("DELETE FROM sessions WHERE id = $1", user.session_id)
        .execute(&state.db)
        .await?;
    Ok(signed_out(&state))
}

#[derive(Serialize, ToSchema)]
pub(crate) struct SessionInfo {
    id: Uuid,
    /// `web` (cookie) or `mobile` (bearer token).
    kind: Kind,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    last_used_at: OffsetDateTime,
    /// True for the Session making this request.
    current: bool,
}

/// List your own Sessions, newest first.
///
/// Never includes token material. `last_used_at` is at most an hour behind.
#[utoipa::path(
    get,
    path = "/me/sessions",
    tag = "auth",
    responses(
        (status = 200, description = "The signed-in User's live Sessions", body = Vec<SessionInfo>),
    )
)]
pub(crate) async fn list_sessions(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<SessionInfo>>, ApiError> {
    let now = state.clock.now();
    let rows = sqlx::query!(
        r#"SELECT id, kind AS "kind: Kind", created_at, last_used_at FROM sessions
         WHERE user_id = $1 AND last_used_at > $2 AND created_at > $3
         ORDER BY created_at DESC, id DESC"#,
        user.id.get(),
        now - IDLE,
        now - ABSOLUTE,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| SessionInfo {
                current: r.id == user.session_id,
                id: r.id,
                kind: r.kind,
                created_at: r.created_at,
                last_used_at: r.last_used_at,
            })
            .collect(),
    ))
}

/// Revoke one of your Sessions.
///
/// Takes effect immediately; your other Sessions are unaffected. A Session id
/// that is not yours is reported as not found.
#[utoipa::path(
    delete,
    path = "/me/sessions/{id}",
    tag = "auth",
    params(("id" = Uuid, Path, description = "The Session id")),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 404, description = "No such Session for this User", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn revoke_session(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM sessions WHERE id = $1 AND user_id = $2",
        id,
        user.id.get()
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    if id == user.session_id {
        return Ok(signed_out(&state));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Log out everywhere: delete all of your Sessions, this one included.
///
/// Clears the session cookie. Web calls must carry the web `Origin`.
#[utoipa::path(
    post,
    path = "/auth/logout-all",
    tag = "auth",
    responses(
        (status = 204, description = "All Sessions revoked"),
    )
)]
pub(crate) async fn logout_all(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    sqlx::query!("DELETE FROM sessions WHERE user_id = $1", user.id.get())
        .execute(&state.db)
        .await?;
    Ok(signed_out(&state))
}

#[cfg(test)]
mod debug_tests {
    use super::*;

    #[test]
    fn debug_output_holds_no_token() {
        let session = NewSession {
            token: "raw-token".into(),
            expires_at: OffsetDateTime::UNIX_EPOCH,
        };
        assert!(!format!("{session:?}").contains("raw-token"));
    }
}
