//! Club invitations: an Organiser asks an existing User into their Book club,
//! and that User accepts or declines. A row is a pending one.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{BookClub, caller, detail, lock};
use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{BookClubId, UserId},
    state::AppState,
    users::UserName,
};

/// Whom to invite.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewClubInvitation {
    user_id: Uuid,
}

/// A Book club asking you to join, and who you would share your Library with.
#[derive(Serialize, ToSchema)]
pub(crate) struct ClubInvitation {
    club_id: Uuid,
    club_name: String,
    /// Null if they have since been removed.
    invited_by: Option<String>,
    /// The display names of everyone in it.
    people: Vec<String>,
}

/// List the Users an Organiser may invite.
///
/// Every User with a display name who is neither in the club nor already asked.
#[utoipa::path(
    get,
    operation_id = "list_invitable_users",
    path = "/book-clubs/{id}/invitable",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    responses(
        (status = 200, description = "Their ids and display names, by name", body = Vec<UserName>),
        (status = 404, description = "No Book club of this id that you organise", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn invitable(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
) -> Result<Json<Vec<UserName>>, ApiError> {
    let mut db = state.db.acquire().await?;
    // A 404 like any read of what is not yours.
    if !caller(&mut db, id, &user).await?.organiser {
        return Err(ApiError::NotFound);
    }
    let users = sqlx::query_as!(
        UserName,
        r#"SELECT u.id, u.display_name::text AS "display_name!"
           FROM users u
           WHERE u.display_name IS NOT NULL AND u.disabled_at IS NULL
             AND NOT EXISTS (SELECT 1 FROM book_club_people p
                             WHERE p.club_id = $1 AND p.user_id = u.id)
             AND NOT EXISTS (SELECT 1 FROM book_club_invitations i
                             WHERE i.club_id = $1 AND i.user_id = u.id)
           ORDER BY u.display_name, u.id"#,
        id.get(),
    )
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(users))
}

/// Invite a User into a Book club.
///
/// For its Organisers only, an Admin outside it included. Inviting someone
/// already asked changes nothing.
#[utoipa::path(
    post,
    operation_id = "invite_to_book_club",
    path = "/book-clubs/{id}/invitations",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    request_body = NewClubInvitation,
    responses(
        (status = 200, description = "The Book club with the invitation", body = BookClub),
        (status = 403, description = "Not one of its Organisers, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours, or no such User", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "They are already in it (`already_in_club`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
    Json(input): Json<NewClubInvitation>,
) -> Result<Json<BookClub>, ApiError> {
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    if !caller.organiser {
        return Err(ApiError::Forbidden);
    }
    // Held, so they can't be removed before the invitation is written.
    sqlx::query_scalar!(
        "SELECT id FROM users WHERE id = $1 AND disabled_at IS NULL FOR KEY SHARE",
        input.user_id,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if super::standing(&mut tx, id, input.user_id.into())
        .await?
        .joined
    {
        return Err(ApiError::ALREADY_IN_CLUB);
    }
    sqlx::query!(
        "INSERT INTO book_club_invitations (club_id, user_id, invited_by, invited_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (club_id, user_id) DO NOTHING",
        id.get(),
        input.user_id,
        user.id.get(),
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok(Json(club))
}

/// Cancel a Club invitation.
///
/// The User is not told.
#[utoipa::path(
    delete,
    operation_id = "cancel_club_invitation",
    path = "/book-clubs/{id}/invitations/{user_id}",
    tag = "book clubs",
    params(
        ("id" = Uuid, Path, description = "Book club id"),
        ("user_id" = Uuid, Path, description = "User id"),
    ),
    responses(
        (status = 200, description = "The Book club without it", body = BookClub),
        (status = 403, description = "Not one of its Organisers, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours, or no such invitation", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn cancel(
    user: AuthUser,
    State(state): State<AppState>,
    Path((id, invited)): Path<(BookClubId, UserId)>,
) -> Result<Json<BookClub>, ApiError> {
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    caller.require_manager()?;
    let gone = sqlx::query!(
        "DELETE FROM book_club_invitations WHERE club_id = $1 AND user_id = $2",
        id.get(),
        invited.get(),
    )
    .execute(&mut *tx)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok(Json(club))
}

/// List the Book clubs that invite you.
///
/// Oldest invitation first.
#[utoipa::path(
    get,
    operation_id = "list_own_club_invitations",
    path = "/me/club-invitations",
    tag = "book clubs",
    responses(
        (status = 200, description = "Your pending Club invitations", body = Vec<ClubInvitation>),
    )
)]
pub(crate) async fn list_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ClubInvitation>>, ApiError> {
    let invitations = sqlx::query_as!(
        ClubInvitation,
        r#"SELECT c.id AS club_id, c.name AS club_name,
                  (SELECT u.display_name::text FROM users u WHERE u.id = i.invited_by)
                      AS invited_by,
                  ARRAY(SELECT u.display_name::text
                        FROM book_club_people p JOIN users u ON u.id = p.user_id
                        WHERE p.club_id = c.id AND u.display_name IS NOT NULL
                        ORDER BY u.display_name, u.id) AS "people!"
           FROM book_club_invitations i
           JOIN book_clubs c ON c.id = i.club_id
           WHERE i.user_id = $1
           ORDER BY i.invited_at, c.id"#,
        user.id.get(),
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(invitations))
}

/// Accept a Club invitation.
///
/// You join the club, and everyone in it may see your Library from then on.
#[utoipa::path(
    post,
    operation_id = "accept_club_invitation",
    path = "/me/club-invitations/{id}/accept",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    responses(
        (status = 204, description = "Joined"),
        (status = 404, description = "No invitation to this club", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn accept(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    sqlx::query_scalar!(
        "SELECT id FROM book_clubs WHERE id = $1 FOR NO KEY UPDATE",
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let asked = sqlx::query!(
        "DELETE FROM book_club_invitations WHERE club_id = $1 AND user_id = $2",
        id.get(),
        user.id.get(),
    )
    .execute(&mut *tx)
    .await?;
    if asked.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    sqlx::query!(
        "INSERT INTO book_club_people (club_id, user_id, organiser, joined_at)
         VALUES ($1, $2, false, $3)
         ON CONFLICT (club_id, user_id) DO NOTHING",
        id.get(),
        user.id.get(),
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Decline a Club invitation.
///
/// Nobody is told.
#[utoipa::path(
    post,
    operation_id = "decline_club_invitation",
    path = "/me/club-invitations/{id}/decline",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    responses(
        (status = 204, description = "Declined"),
        (status = 404, description = "No invitation to this club", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn decline(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
) -> Result<StatusCode, ApiError> {
    let gone = sqlx::query!(
        "DELETE FROM book_club_invitations WHERE club_id = $1 AND user_id = $2",
        id.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if gone.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
