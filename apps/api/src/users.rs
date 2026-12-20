//! Users: choosing and changing the display name.

use axum::{Json, extract::State};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    auth::{AuthUser, routes::Me, sessions::internal},
    error::ApiError,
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
