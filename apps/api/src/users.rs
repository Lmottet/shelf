//! Users: display name and Session management.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, SESSION_COOKIE, routes::Me, sessions::internal, set_cookie},
    error::ApiError,
    extract::{Json, Path},
    openapi::Problem,
    state::AppState,
};

const MAX_NAME_CHARS: usize = 40;

#[derive(Deserialize, ToSchema)]
pub struct UpdateMe {
    /// 1 to 40 characters, unique case-insensitively among Users.
    display_name: String,
}

/// Choose or change your display name.
///
/// Never assigned automatically: Users pick one after first login (the Google
/// name is offered as `google_name`). Another User's name, compared
/// case-insensitively, is a conflict.
#[utoipa::path(
    patch,
    path = "/me",
    tag = "auth",
    security(("bearer" = []), ("cookie" = [])),
    request_body = UpdateMe,
    responses(
        (status = 200, description = "The signed-in User with the new name", body = Me),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another User already has this name", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Empty, too long or containing control characters", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_me(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<UpdateMe>,
) -> Result<Json<Me>, ApiError> {
    let name = input.display_name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(ApiError::Validation(format!(
            "display_name must be 1 to {MAX_NAME_CHARS} characters, without control characters"
        )));
    }
    sqlx::query!(
        "UPDATE users SET display_name = $1 WHERE id = $2",
        name,
        user.id
    )
    .execute(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            ApiError::Conflict("this display name is taken".into())
        }
        _ => internal(e),
    })?;
    crate::auth::routes::me(user, State(state)).await
}

#[derive(Serialize, ToSchema)]
pub struct SessionInfo {
    id: Uuid,
    /// `web` (cookie) or `mobile` (bearer token).
    kind: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    last_used_at: OffsetDateTime,
    /// True for the Session making this request.
    current: bool,
}

/// List your own Sessions, newest first.
///
/// Never includes token material.
#[utoipa::path(
    get,
    path = "/me/sessions",
    tag = "auth",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "The signed-in User's live Sessions", body = Vec<SessionInfo>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_sessions(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<SessionInfo>>, ApiError> {
    let rows = sqlx::query!(
        "SELECT id, kind, created_at, last_used_at FROM sessions
         WHERE user_id = $1 ORDER BY created_at DESC, id DESC",
        user.id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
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
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "The Session id")),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Missing or wrong Origin on a cookie-authenticated call", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Session for this User", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn revoke_session(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM sessions WHERE id = $1 AND user_id = $2",
        id,
        user.id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let mut res = StatusCode::NO_CONTENT.into_response();
    if id == user.session_id {
        res.headers_mut().append(
            header::SET_COOKIE,
            set_cookie(&state, SESSION_COOKIE, "", "/", 0),
        );
    }
    Ok(res)
}

/// Log out everywhere: delete all of your Sessions, this one included.
///
/// Clears the session cookie. Web calls must carry the web `Origin`.
#[utoipa::path(
    post,
    path = "/auth/logout-all",
    tag = "auth",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 204, description = "All Sessions revoked"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Missing or wrong Origin on a cookie-authenticated call", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many requests from this IP", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn logout_all(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Response, ApiError> {
    sqlx::query!("DELETE FROM sessions WHERE user_id = $1", user.id)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    let mut res = StatusCode::NO_CONTENT.into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        set_cookie(&state, SESSION_COOKIE, "", "/", 0),
    );
    Ok(res)
}
