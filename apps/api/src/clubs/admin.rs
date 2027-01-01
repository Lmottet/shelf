//! What an Admin does across Book clubs: see them all, and say who is an
//! Organiser.

use axum::{extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, Role},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::UserId,
    state::AppState,
};

/// One Book club, as an Admin overseeing them sees it.
#[derive(Serialize, ToSchema)]
pub(crate) struct AdminBookClub {
    id: Uuid,
    name: String,
    people: i64,
    /// Empty for a club left without one, which an Admin then appoints.
    organisers: Vec<String>,
}

/// List every Book club.
///
/// Admin only: names, sizes and Organisers, never what a club does.
#[utoipa::path(
    get,
    operation_id = "list_all_book_clubs",
    path = "/admin/book-clubs",
    tag = "book clubs",
    responses(
        (status = 200, description = "Every Book club, by name", body = Vec<AdminBookClub>),
    )
)]
pub(crate) async fn list(
    _: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<AdminBookClub>>, ApiError> {
    let clubs = sqlx::query_as!(
        AdminBookClub,
        r#"SELECT c.id, c.name,
                  (SELECT count(*) FROM book_club_people p WHERE p.club_id = c.id) AS "people!",
                  ARRAY(SELECT coalesce(u.display_name::text, '')
                        FROM book_club_people p JOIN users u ON u.id = p.user_id
                        WHERE p.club_id = c.id AND p.organiser AND u.disabled_at IS NULL
                        ORDER BY u.display_name, u.id) AS "organisers!"
           FROM book_clubs c
           ORDER BY lower(c.name), c.id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(clubs))
}

/// Make a User an Organiser.
///
/// They may then create Book clubs.
#[utoipa::path(
    put,
    operation_id = "grant_organiser",
    path = "/users/{id}/organiser",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "They are an Organiser"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn grant(
    _: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<UserId>,
) -> Result<StatusCode, ApiError> {
    let found = sqlx::query!("UPDATE users SET organiser = true WHERE id = $1", id.get())
        .execute(&state.db)
        .await?;
    if found.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Stop a User being an Organiser.
///
/// They stay in their Book clubs and no longer organise any. An Admin is always
/// one.
#[utoipa::path(
    delete,
    operation_id = "revoke_organiser",
    path = "/users/{id}/organiser",
    tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204, description = "They are not an Organiser"),
        (status = 403, description = "An Admin is always one, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No User with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn revoke(
    _: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<UserId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    // The clubs before the User, as every club write takes them.
    sqlx::query_scalar!(
        "SELECT id FROM book_clubs
         WHERE id IN (SELECT club_id FROM book_club_people WHERE user_id = $1 AND organiser)
         ORDER BY id FOR NO KEY UPDATE",
        id.get(),
    )
    .fetch_all(&mut *tx)
    .await?;
    let role = sqlx::query_scalar!(
        r#"SELECT role AS "role: Role" FROM users WHERE id = $1 FOR NO KEY UPDATE"#,
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if matches!(role, Role::Admin) {
        return Err(ApiError::Forbidden);
    }
    sqlx::query!("UPDATE users SET organiser = false WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "UPDATE book_club_people SET organiser = false WHERE user_id = $1",
        id.get(),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
