//! Book clubs, who is in them, and their invitations (GLOSSARY.md, ADR 0019).
//! Sharing a Book club is what puts two Users in each other's Circle: the SQL
//! function `in_circle` is that rule, and every read of someone else's data asks
//! it.
//!
//! A change to a club or its people locks the club's row first, so that two
//! Organisers cannot both leave as "not the last". Whoever is not in a club gets
//! the 404 of a missing one, but for an Admin, who manages them all.

pub(crate) mod admin;
pub(crate) mod invitations;
pub(crate) mod people;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{BookClubId, UserId},
    limits::BOOK_CLUB_NAME_CHARS,
    state::AppState,
    text,
};

/// A User named in a Book club.
#[derive(Serialize, ToSchema)]
pub(crate) struct ClubUser {
    id: Uuid,
    /// Null until they have chosen one.
    display_name: Option<String>,
}

/// One of your Book clubs, in a list.
#[derive(Serialize, ToSchema)]
pub(crate) struct BookClubSummary {
    id: Uuid,
    name: String,
    /// How many Users are in it.
    people: i64,
    /// Whether you are one of its Organisers.
    organiser: bool,
}

/// One User in a Book club.
#[derive(Serialize, ToSchema)]
pub(crate) struct ClubPerson {
    user: ClubUser,
    organiser: bool,
    /// Whether they may be made an Organiser of it.
    allowed_to_organise: bool,
    /// Whether they are its only Organiser, who can neither leave it nor stop
    /// organising it. An Admin can still make them.
    last_organiser: bool,
    you_may: YouMay,
}

/// What you may do to one User of a Book club. Leaving it yourself is not
/// removing: anyone in it may, but for its last Organiser.
#[derive(Serialize, ToSchema)]
pub(crate) struct YouMay {
    /// Take them out of it.
    remove: bool,
    /// Make them one of its Organisers.
    appoint: bool,
    /// Stop them organising it.
    demote: bool,
}

/// A Club invitation nobody has answered yet.
#[derive(Serialize, ToSchema)]
pub(crate) struct PendingInvitation {
    user: ClubUser,
    #[serde(with = "time::serde::rfc3339")]
    invited_at: OffsetDateTime,
}

/// One Book club in detail.
#[derive(Serialize, ToSchema)]
pub(crate) struct BookClub {
    id: Uuid,
    name: String,
    /// Whether you are in it. False only for an Admin managing it.
    joined: bool,
    /// Whether you are one of its Organisers.
    organiser: bool,
    /// Whether you may rename or delete it and manage its people: an Organiser
    /// of it, or an Admin.
    can_manage: bool,
    /// By display name.
    people: Vec<ClubPerson>,
    /// Empty unless you may manage it.
    invitations: Vec<PendingInvitation>,
}

/// A Book club's name, as typed.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct BookClubName {
    name: String,
}

impl BookClubName {
    fn checked(&self) -> Result<String, ApiError> {
        text::typed(&self.name, BOOK_CLUB_NAME_CHARS).ok_or_else(|| {
            ApiError::Validation(format!(
                "name must be 1 to {BOOK_CLUB_NAME_CHARS} characters"
            ))
        })
    }
}

/// How a User stands to one Book club.
#[derive(Clone, Copy)]
pub(crate) struct Standing {
    pub(crate) joined: bool,
    pub(crate) organiser: bool,
}

/// How `user` stands to the club; neither for a club that is not there.
pub(crate) async fn standing(
    db: &mut PgConnection,
    club: BookClubId,
    user: UserId,
) -> Result<Standing, sqlx::Error> {
    let found = sqlx::query_scalar!(
        "SELECT organiser FROM book_club_people WHERE club_id = $1 AND user_id = $2",
        club.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?;
    Ok(Standing {
        joined: found.is_some(),
        organiser: found == Some(true),
    })
}

/// What a caller may do to a club they can see.
#[derive(Clone, Copy)]
pub(crate) struct Caller {
    pub(crate) id: UserId,
    pub(crate) joined: bool,
    pub(crate) organiser: bool,
    pub(crate) admin: bool,
}

impl Caller {
    pub(crate) fn can_manage(self) -> bool {
        self.organiser || self.admin
    }

    /// 403 unless they organise it or are an Admin.
    pub(crate) fn require_manager(self) -> Result<(), ApiError> {
        if self.can_manage() {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }
}

/// Lock the club's row until the transaction ends, and say what `user` is to
/// it: 404 for one that is not there, or that they are neither in nor an Admin.
pub(crate) async fn lock(
    db: &mut PgConnection,
    club: BookClubId,
    user: &AuthUser,
) -> Result<Caller, ApiError> {
    sqlx::query_scalar!(
        "SELECT id FROM book_clubs WHERE id = $1 FOR NO KEY UPDATE",
        club.get(),
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or(ApiError::NotFound)?;
    caller(db, club, user).await
}

async fn caller(
    db: &mut PgConnection,
    club: BookClubId,
    user: &AuthUser,
) -> Result<Caller, ApiError> {
    let Standing { joined, organiser } = standing(db, club, user.id).await?;
    let admin = matches!(user.role, Role::Admin);
    if !(joined || admin) {
        return Err(ApiError::NotFound);
    }
    Ok(Caller {
        id: user.id,
        joined,
        organiser,
        admin,
    })
}

/// The club as `caller` sees it.
pub(crate) async fn detail(
    db: &mut PgConnection,
    club: BookClubId,
    caller: Caller,
) -> Result<BookClub, ApiError> {
    let name = sqlx::query_scalar!("SELECT name FROM book_clubs WHERE id = $1", club.get())
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let people = sqlx::query!(
        r#"SELECT u.id, u.display_name::text AS display_name, p.organiser,
                  (u.organiser OR u.role = 'admin') AS "allowed!"
           FROM book_club_people p
           JOIN users u ON u.id = p.user_id
           WHERE p.club_id = $1
           ORDER BY u.display_name, u.id"#,
        club.get(),
    )
    .fetch_all(&mut *db)
    .await?;
    let organisers = people.iter().filter(|p| p.organiser).count();
    let people = people
        .into_iter()
        .map(|r| {
            let (id, organiser) = (UserId::from(r.id), r.organiser);
            let other = id != caller.id;
            ClubPerson {
                user: ClubUser {
                    id: r.id,
                    display_name: r.display_name,
                },
                organiser,
                allowed_to_organise: r.allowed,
                last_organiser: organiser && organisers == 1,
                you_may: YouMay {
                    remove: other && people::may_remove(caller, organiser).is_ok(),
                    appoint: !organiser && r.allowed && caller.can_manage(),
                    demote: organiser && people::may_demote(caller, id).is_ok(),
                },
            }
        })
        .collect();
    let invitations = if caller.can_manage() {
        sqlx::query!(
            r#"SELECT u.id, u.display_name::text AS display_name, i.invited_at
               FROM book_club_invitations i
               JOIN users u ON u.id = i.user_id
               WHERE i.club_id = $1
               ORDER BY i.invited_at, u.id"#,
            club.get(),
        )
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|r| PendingInvitation {
            user: ClubUser {
                id: r.id,
                display_name: r.display_name,
            },
            invited_at: r.invited_at,
        })
        .collect()
    } else {
        Vec::new()
    };
    Ok(BookClub {
        id: club.get(),
        name,
        joined: caller.joined,
        organiser: caller.organiser,
        can_manage: caller.can_manage(),
        people,
        invitations,
    })
}

/// List your Book clubs.
///
/// Those you are in, by name.
#[utoipa::path(
    get,
    operation_id = "list_book_clubs",
    path = "/book-clubs",
    tag = "book clubs",
    responses(
        (status = 200, description = "Your Book clubs", body = Vec<BookClubSummary>),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<BookClubSummary>>, ApiError> {
    let clubs = sqlx::query_as!(
        BookClubSummary,
        r#"SELECT c.id, c.name, mine.organiser,
                  (SELECT count(*) FROM book_club_people p WHERE p.club_id = c.id) AS "people!"
           FROM book_club_people mine
           JOIN book_clubs c ON c.id = mine.club_id
           WHERE mine.user_id = $1
           ORDER BY lower(c.name), c.id"#,
        user.id.get(),
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(clubs))
}

/// Create a Book club.
///
/// For an Organiser, who becomes the first Organiser of it.
#[utoipa::path(
    post,
    operation_id = "create_book_club",
    path = "/book-clubs",
    tag = "book clubs",
    request_body = BookClubName,
    responses(
        (status = 201, description = "The new Book club", body = BookClub),
        (status = 403, description = "Not an Organiser, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A name blank or too long", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<BookClubName>,
) -> Result<(StatusCode, Json<BookClub>), ApiError> {
    let name = input.checked()?;
    let mut tx = state.db.begin().await?;
    // Held, so that an Admin taking the permission away waits for the club.
    let allowed = sqlx::query_scalar!(
        r#"SELECT (organiser OR role = 'admin') AS "allowed!" FROM users
           WHERE id = $1 FOR NO KEY UPDATE"#,
        user.id.get(),
    )
    .fetch_one(&mut *tx)
    .await?;
    if !allowed {
        return Err(ApiError::Forbidden);
    }
    let id = BookClubId::new();
    let now = state.clock.now();
    sqlx::query!(
        "INSERT INTO book_clubs (id, name, created_at, updated_at) VALUES ($1, $2, $3, $3)",
        id.get(),
        name,
        now,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO book_club_people (club_id, user_id, organiser, joined_at)
         VALUES ($1, $2, true, $3)",
        id.get(),
        user.id.get(),
        now,
    )
    .execute(&mut *tx)
    .await?;
    let caller = caller(&mut tx, id, &user).await?;
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(club)))
}

/// Read a Book club.
///
/// For the Users in it, and for an Admin, who manages it without being in it.
#[utoipa::path(
    get,
    operation_id = "get_book_club",
    path = "/book-clubs/{id}",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    responses(
        (status = 200, description = "The Book club", body = BookClub),
        (status = 404, description = "No such Book club of yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
) -> Result<Json<BookClub>, ApiError> {
    let mut db = state.db.acquire().await?;
    let caller = caller(&mut db, id, &user).await?;
    Ok(Json(detail(&mut db, id, caller).await?))
}

/// Rename a Book club.
///
/// For its Organisers, and for an Admin.
#[utoipa::path(
    patch,
    operation_id = "rename_book_club",
    path = "/book-clubs/{id}",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    request_body = BookClubName,
    responses(
        (status = 200, description = "The Book club as it now is", body = BookClub),
        (status = 403, description = "Not one of its Organisers, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A name blank or too long", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn rename(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
    Json(input): Json<BookClubName>,
) -> Result<Json<BookClub>, ApiError> {
    let name = input.checked()?;
    let mut tx = state.db.begin().await?;
    let caller = lock(&mut tx, id, &user).await?;
    caller.require_manager()?;
    sqlx::query!(
        "UPDATE book_clubs SET name = $2, updated_at = $3 WHERE id = $1",
        id.get(),
        name,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    let club = detail(&mut tx, id, caller).await?;
    tx.commit().await?;
    Ok(Json(club))
}

/// Delete a Book club.
///
/// Its Meetings and their Answers go with it. It cannot be undone.
#[utoipa::path(
    delete,
    operation_id = "delete_book_club",
    path = "/book-clubs/{id}",
    tag = "book clubs",
    params(("id" = Uuid, Path, description = "Book club id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 403, description = "Not one of its Organisers, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Book club of yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<BookClubId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    lock(&mut tx, id, &user).await?.require_manager()?;
    sqlx::query!("DELETE FROM book_clubs WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // The Meetings went with it, and the Guilds that posted them post nothing.
    crate::discord::guild_settings_saved(&state).await;
    state.timer_wake.notify_one();
    Ok(StatusCode::NO_CONTENT)
}
