//! Users: the signed-in User and their display name.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::{ApiError, Problem},
    extract::Json,
    state::AppState,
};

const MAX_NAME_CHARS: usize = 40;

#[derive(Serialize, ToSchema)]
pub struct Me {
    id: Uuid,
    email: String,
    /// Chosen by the User; null until they pick one.
    display_name: Option<String>,
    /// The name on the Google account, offered as the display-name choice.
    google_name: Option<String>,
    role: Role,
}

/// The signed-in User.
///
/// Works with the session cookie or a bearer token.
#[utoipa::path(
    get,
    path = "/me",
    tag = "auth",
    responses(
        (status = 200, description = "The signed-in User", body = Me),
    )
)]
pub async fn me(user: AuthUser, State(state): State<AppState>) -> Result<Json<Me>, ApiError> {
    let row = sqlx::query!(
        r#"SELECT email::text AS "email!", display_name::text AS display_name, google_name
           FROM users WHERE id = $1"#,
        user.id
    )
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Me {
        id: user.id,
        email: row.email,
        display_name: row.display_name,
        google_name: row.google_name,
        role: user.role,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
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
    request_body = UpdateMe,
    responses(
        (status = 200, description = "The signed-in User with the new name", body = Me),
        (status = 409, description = "Another User already has this name", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Empty, too long or containing control characters", body = Problem, content_type = "application/problem+json"),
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
    .await?;
    me(user, State(state)).await
}
