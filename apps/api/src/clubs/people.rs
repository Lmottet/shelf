//! Who leaves a Book club, is removed from it, or starts or stops organising
//! it. An Organiser removes ordinary Users; only an Admin removes another
//! Organiser. The last Organiser cannot walk away from their club.

use axum::{extract::State, http::StatusCode};
use sqlx::PgConnection;

use super::{BookClub, Caller, detail, lock, standing};
use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{BookClubId, UserId},
    state::AppState,
};

/// Refuses when the club's only Organiser is the one stepping away.
async fn keeps_an_organiser(
    db: &mut PgConnection,
    club: BookClubId,
    leaving: UserId,
) -> Result<(), ApiError> {
    let another = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM book_club_people
               WHERE club_id = $1 AND user_id <> $2 AND organiser) AS "another!""#,
        club.get(),
        leaving.get(),
    )
    .fetch_one(db)
    .await?;
    if another {
        Ok(())
    } else {
        Err(ApiError::LAST_ORGANISER)
    }
}

/// Take `user` out of the club, with their Answers to its Meetings to come.
async fn take_out(
    db: &mut PgConnection,
    club: BookClubId,
    user: UserId,
    state: &AppState,
) -> Result<(), ApiError> {
    // Every write of an Answer takes the Meeting's lock.
    let meetings = sqlx::query_scalar!(
        "SELECT id FROM meetings WHERE club_id = $1 AND starts_at > $2 ORDER BY id FOR UPDATE",
        club.get(),
        state.clock.now(),
    )
    .fetch_all(&mut *db)
    .await?;
    sqlx::query!(
        "DELETE FROM meeting_answers WHERE user_id = $1 AND meeting_id = ANY($2)",
        user.get(),
        &meetings,
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "DELETE FROM book_club_people WHERE club_id = $1 AND user_id = $2",
        club.get(),
        user.get(),
    )
    .execute(db)
    .await?;
    Ok(())
}

/// May `caller` remove `other`, who is not themselves?
pub(super) fn may_remove(caller: Caller, other_organises: bool) -> Result<(), ApiError> {
    if caller.admin || (caller.organiser && !other_organises) {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

/// May `caller` stop `other` organising? Their own, or anyone's for an Admin.
pub(super) fn may_demote(caller: Caller, other: UserId) -> Result<(), ApiError> {
    if caller.admin || other == caller.id {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

/// Leave a Book club, or remove someone from it.
///
/// Their Answers to Meetings to come go with them.
#[utoipa::path(
    delete,
    operation_id = "remove_from_book_club",
    path = "/book-clubs/{id}/people/{user_id}",
    tag = "book clubs",
    params(
        ("id" = Uuid, Path, description = "Book club id"),
        ("user_id" = Uuid, Path, description = "User id; your own to leave"),
    ),
    responses(
        (status = 204, description = "Gone from the club"),
        (status = 403, description = "Not yours to remove, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours, or they are not in it", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "You are its last Organiser (`last_organiser`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path((id, other)): Path<(BookClubId, UserId)>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    let theirs = standing(&mut tx, id, other).await?;
    if !theirs.joined {
        return Err(ApiError::NotFound);
    }
    if other != user.id {
        may_remove(caller, theirs.organiser)?;
    } else if theirs.organiser {
        keeps_an_organiser(&mut tx, id, other).await?;
    }
    take_out(&mut tx, id, other, &state).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Make someone in a Book club one of its Organisers.
///
/// They need the Organiser permission.
#[utoipa::path(
    put,
    operation_id = "add_club_organiser",
    path = "/book-clubs/{id}/organisers/{user_id}",
    tag = "book clubs",
    params(
        ("id" = Uuid, Path, description = "Book club id"),
        ("user_id" = Uuid, Path, description = "User id"),
    ),
    responses(
        (status = 200, description = "The Book club as it now is", body = BookClub),
        (status = 403, description = "Not one of its Organisers, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours, or they are not in it", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "They are not an Organiser (`not_an_organiser`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn add_organiser(
    user: AuthUser,
    State(state): State<AppState>,
    Path((id, other)): Path<(BookClubId, UserId)>,
) -> Result<Json<BookClub>, ApiError> {
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    caller.require_manager()?;
    // Held, so that an Admin taking the permission away waits.
    let allowed = sqlx::query_scalar!(
        r#"SELECT (u.organiser OR u.role = 'admin') AS "allowed!"
           FROM book_club_people p JOIN users u ON u.id = p.user_id
           WHERE p.club_id = $1 AND p.user_id = $2
           FOR NO KEY UPDATE OF u"#,
        id.get(),
        other.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if !allowed {
        return Err(ApiError::NOT_AN_ORGANISER);
    }
    set(&mut tx, id, other, true).await?;
    // Read again: they may have appointed themselves, as an Admin in the club.
    let caller = super::caller(&mut tx, id, &user).await?;
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok(Json(club))
}

/// Stop someone organising a Book club.
///
/// They stay in it. For an Admin, or for the Organiser themselves.
#[utoipa::path(
    delete,
    operation_id = "remove_club_organiser",
    path = "/book-clubs/{id}/organisers/{user_id}",
    tag = "book clubs",
    params(
        ("id" = Uuid, Path, description = "Book club id"),
        ("user_id" = Uuid, Path, description = "User id"),
    ),
    responses(
        (status = 200, description = "The Book club as it now is", body = BookClub),
        (status = 403, description = "Only an Admin removes another Organiser, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours, or they are not in it", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "You are its last Organiser (`last_organiser`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove_organiser(
    user: AuthUser,
    State(state): State<AppState>,
    Path((id, other)): Path<(BookClubId, UserId)>,
) -> Result<Json<BookClub>, ApiError> {
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    let theirs = standing(&mut tx, id, other).await?;
    if !theirs.joined {
        return Err(ApiError::NotFound);
    }
    may_demote(caller, other)?;
    if other == user.id && theirs.organiser {
        keeps_an_organiser(&mut tx, id, other).await?;
    }
    set(&mut tx, id, other, false).await?;
    let caller = super::caller(&mut tx, id, &user).await?;
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok(Json(club))
}

async fn set(
    db: &mut PgConnection,
    club: BookClubId,
    user: UserId,
    organiser: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE book_club_people SET organiser = $3 WHERE club_id = $1 AND user_id = $2",
        club.get(),
        user.get(),
        organiser,
    )
    .execute(db)
    .await?;
    Ok(())
}
