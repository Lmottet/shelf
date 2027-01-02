//! What an Admin does to a User's way in: disabling them, enabling them again
//! and moving them to another Google account. Never to an Admin, and nothing
//! the User recorded changes.
//!
//! Each change and the end of the User's Sessions commit together, with the
//! User's row locked, which sign-in locks too (`users::recognise`).

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, Role, sessions},
    discord,
    email::Email,
    error::{self, ApiError, Problem},
    extract::{Json, Path},
    ids::UserId,
    state::AppState,
};

/// Lock the User an Admin is about to change.
async fn lock_member(tx: &mut PgConnection, id: Uuid) -> Result<UserId, ApiError> {
    let role = sqlx::query_scalar!(
        r#"SELECT role AS "role: Role" FROM users WHERE id = $1 FOR UPDATE"#,
        id
    )
    .fetch_optional(tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if role == Role::Admin {
        return Err(ApiError::Forbidden);
    }
    Ok(UserId::from(id))
}

/// Disable a User.
///
/// Admin only, and Admins cannot be disabled. All their Sessions end at once,
/// they cannot sign in and the bot refuses their Library commands, until they
/// are enabled again. Nothing of theirs is removed. Disabling a disabled User
/// changes nothing.
#[utoipa::path(
    put,
    operation_id = "disable_user",
    path = "/users/{id}/disabled",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "Disabled"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn disable(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let user = lock_member(&mut tx, id).await?;
    sqlx::query!(
        "UPDATE users SET disabled_at = COALESCE(disabled_at, $2) WHERE id = $1",
        id,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    sessions::end_all(&mut tx, user).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Enable a User again.
///
/// Admin only. They can sign in again; the Sessions they had stay ended.
/// Enabling a User who is not disabled changes nothing.
#[utoipa::path(
    delete,
    operation_id = "enable_user",
    path = "/users/{id}/disabled",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "Enabled"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn enable(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_member(&mut tx, id).await?;
    sqlx::query!("UPDATE users SET disabled_at = NULL WHERE id = $1", id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewEmail {
    /// The address of the Google account they will sign in with.
    email: String,
}

/// Change a User's email, and so the Google account they sign in with.
///
/// Admin only, and not for an Admin. The account they used stops working, their
/// Sessions end and their Discord link is removed. The first sign-in with a
/// Google account of the new address takes over the same User. The address may
/// be the one they already have, for an account made again. A disabled User
/// stays disabled.
#[utoipa::path(
    put,
    operation_id = "change_user_email",
    path = "/users/{id}/email",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = NewEmail,
    responses(
        (status = 204, description = "Changed"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The address is another User's (`email_of_user`), kept for an Admin (`email_of_admin`) or invited (`email_invited`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn change_email(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<NewEmail>,
) -> Result<StatusCode, ApiError> {
    let email = Email::parse(&input.email)
        .ok_or_else(|| ApiError::Validation("email is not valid".into()))?;
    let mut tx = state.db.begin().await?;
    let user = lock_member(&mut tx, id).await?;
    if state.config.admin_emails.contains(&email) {
        return Err(ApiError::EMAIL_OF_ADMIN);
    }
    let invited = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM invitations
           WHERE email = $1 AND status = 'pending') AS "invited!""#,
        email.as_str(),
    )
    .fetch_one(&mut *tx)
    .await?;
    if invited {
        return Err(ApiError::EMAIL_INVITED);
    }
    sqlx::query!(
        "UPDATE users SET email = $2, google_sub = NULL, google_name = NULL WHERE id = $1",
        id,
        email.as_str(),
    )
    .execute(&mut *tx)
    .await
    .map_err(error::on_constraint(
        "users_email_key",
        ApiError::EMAIL_OF_USER,
    ))?;
    sessions::end_all(&mut tx, user).await?;
    discord::links::remove_in(&mut tx, user).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
