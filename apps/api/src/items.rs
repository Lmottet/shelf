//! Library Items: one Edition in one Library, owned or on the Wishlist, with
//! the owner's rating and private notes.
//!
//! Two shapes leave this module. [`LibraryItemView`] is what any viewer gets
//! and has no notes field at all; its query never selects the column.
//! [`OwnLibraryItem`] adds the notes and is only built for the owner. Every
//! item read first goes through `libraries::read` so Library visibility is
//! decided in one place.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, sessions::internal},
    editions::{self, Edition, EditionRow, present},
    error::ApiError,
    libraries::{self, Scope},
    openapi::Problem,
    state::AppState,
    tags,
};

const MAX_NOTES_CHARS: usize = 20_000;

// Where a Library Item stands, derived from its latest Reading (see `readings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadingStatus {
    NotStarted,
    Reading,
    Finished,
    /// The latest Reading was abandoned (did not finish).
    Abandoned,
}

impl ReadingStatus {
    pub(crate) fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "not_started" => Ok(Self::NotStarted),
            "reading" => Ok(Self::Reading),
            "finished" => Ok(Self::Finished),
            "abandoned" => Ok(Self::Abandoned),
            other => Err(ApiError::Internal(format!("reading status {other:?}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Ownership {
    Owned,
    /// Wanted but not owned yet.
    Wishlist,
}

impl Ownership {
    fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "owned" => Ok(Self::Owned),
            "wishlist" => Ok(Self::Wishlist),
            other => Err(ApiError::Internal(format!("item ownership {other:?}"))),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Owned => "owned",
            Self::Wishlist => "wishlist",
        }
    }
}

/// A Tag applied to a Library Item. Viewers get the spoiler flag so clients
/// can blur it.
#[derive(Serialize, ToSchema)]
pub struct ItemTag {
    pub(crate) id: Uuid,
    pub(crate) name: String,
    pub(crate) is_spoiler: bool,
    /// `#rrggbb`.
    pub(crate) color: String,
}

/// One Library Item as a viewer sees it: Edition metadata, ownership
/// (Wishlist marked), rating and Tags, and never notes.
#[derive(Serialize, ToSchema)]
pub struct LibraryItemView {
    id: Uuid,
    edition: Edition,
    ownership: Ownership,
    /// Derived from the latest Reading.
    reading_status: ReadingStatus,
    /// 1 to 5, or null when unrated.
    rating: Option<i16>,
    tags: Vec<ItemTag>,
}

/// One of your own Library Items, with your private notes.
#[derive(Serialize, ToSchema)]
pub struct OwnLibraryItem {
    id: Uuid,
    edition: Edition,
    ownership: Ownership,
    /// Derived from the latest Reading.
    reading_status: ReadingStatus,
    /// 1 to 5, or null when unrated.
    rating: Option<i16>,
    /// Only ever returned to you.
    notes: Option<String>,
    tags: Vec<ItemTag>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// The items of a Library the caller has already been allowed to see, in the
/// viewer's shape. There is deliberately no notes column here.
pub async fn view_items(
    db: &sqlx::PgPool,
    library_id: Uuid,
) -> Result<Vec<LibraryItemView>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.ownership, i.rating, s.status AS "reading_status!",
                  e.id AS edition_id, e.title, e.authors, e.cover_url,
                  e.publication_year, e.language, e.format, e.isbn13,
                  e.manual_isbn13, e.source, e.fetched_at, e.admin_locked
           FROM library_items i
           JOIN editions e ON e.id = i.edition_id
           JOIN library_item_reading_status s ON s.library_item_id = i.id
           WHERE i.library_id = $1
           ORDER BY i.created_at, i.id"#,
        library_id,
    )
    .fetch_all(db)
    .await
    .map_err(internal)?;
    let mut tags = tags::for_items(db, rows.iter().map(|r| r.id).collect()).await?;
    rows.into_iter()
        .map(|r| {
            Ok(LibraryItemView {
                id: r.id,
                ownership: Ownership::parse(&r.ownership)?,
                reading_status: ReadingStatus::parse(&r.reading_status)?,
                rating: r.rating,
                tags: tags.remove(&r.id).unwrap_or_default(),
                edition: Edition::from_row(EditionRow {
                    id: r.edition_id,
                    title: r.title,
                    authors: r.authors,
                    cover_url: r.cover_url,
                    publication_year: r.publication_year,
                    language: r.language,
                    format: r.format,
                    isbn13: r.isbn13,
                    manual_isbn13: r.manual_isbn13,
                    source: r.source,
                    fetched_at: r.fetched_at,
                    admin_locked: r.admin_locked,
                })?,
            })
        })
        .collect()
}

/// The viewer's own Library id; the read goes through `libraries::read`.
pub(crate) async fn own_library(state: &AppState, user: &AuthUser) -> Result<Uuid, ApiError> {
    libraries::read(&state.db, user.id, Scope::Own)
        .await?
        .into_iter()
        .next()
        .map(|l| l.id())
        .ok_or(ApiError::NotFound)
}

/// The caller's Library id, or the usual 404 unless `item` is one of its
/// Library Items. Another User's item answers exactly like a missing one.
pub(crate) async fn require_own_item(
    state: &AppState,
    user: &AuthUser,
    item: Uuid,
) -> Result<Uuid, ApiError> {
    let library = own_library(state, user).await?;
    let found = sqlx::query_scalar!(
        "SELECT id FROM library_items WHERE id = $1 AND library_id = $2",
        item,
        library
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    found.map(|_| library).ok_or(ApiError::NotFound)
}

/// Your own items (with notes), all of them or just `item`.
async fn own_items(
    state: &AppState,
    library_id: Uuid,
    item: Option<Uuid>,
) -> Result<Vec<OwnLibraryItem>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.ownership, i.rating, i.notes, i.created_at, s.status AS "reading_status!",
                  e.id AS edition_id, e.title, e.authors, e.cover_url,
                  e.publication_year, e.language, e.format, e.isbn13,
                  e.manual_isbn13, e.source, e.fetched_at, e.admin_locked
           FROM library_items i
           JOIN editions e ON e.id = i.edition_id
           JOIN library_item_reading_status s ON s.library_item_id = i.id
           WHERE i.library_id = $1 AND ($2::uuid IS NULL OR i.id = $2)
           ORDER BY i.created_at, i.id"#,
        library_id,
        item,
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    let mut tags = tags::for_items(&state.db, rows.iter().map(|r| r.id).collect()).await?;
    rows.into_iter()
        .map(|r| {
            Ok(OwnLibraryItem {
                id: r.id,
                ownership: Ownership::parse(&r.ownership)?,
                reading_status: ReadingStatus::parse(&r.reading_status)?,
                rating: r.rating,
                notes: r.notes,
                tags: tags.remove(&r.id).unwrap_or_default(),
                created_at: r.created_at,
                edition: Edition::from_row(EditionRow {
                    id: r.edition_id,
                    title: r.title,
                    authors: r.authors,
                    cover_url: r.cover_url,
                    publication_year: r.publication_year,
                    language: r.language,
                    format: r.format,
                    isbn13: r.isbn13,
                    manual_isbn13: r.manual_isbn13,
                    source: r.source,
                    fetched_at: r.fetched_at,
                    admin_locked: r.admin_locked,
                })?,
            })
        })
        .collect()
}

pub(crate) async fn own_item(
    state: &AppState,
    library_id: Uuid,
    item: Uuid,
) -> Result<OwnLibraryItem, ApiError> {
    own_items(state, library_id, Some(item))
        .await?
        .into_iter()
        .next()
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize, ToSchema)]
pub struct AddItem {
    /// A shared Edition, or one of your own manual Editions.
    edition_id: Uuid,
    ownership: Ownership,
}

/// Add an Edition to your Library.
///
/// One Library Item per Edition: adding it again is a conflict. A collector's
/// and a standard Edition are different Editions, so both can be added.
/// Another User's manual Edition is a 404.
#[utoipa::path(
    post,
    path = "/me/library/items",
    tag = "items",
    security(("bearer" = []), ("cookie" = [])),
    request_body = AddItem,
    responses(
        (status = 201, description = "The new Library Item", body = OwnLibraryItem),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Edition is already in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Unknown ownership", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<AddItem>,
) -> Result<(StatusCode, Json<OwnLibraryItem>), ApiError> {
    let library = own_library(&state, &user).await?;
    editions::visible(&state.db, user.id, input.edition_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let id = Uuid::now_v7();
    let now = state.clock.now();
    let inserted = sqlx::query!(
        "INSERT INTO library_items (id, library_id, edition_id, ownership, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)
         ON CONFLICT (library_id, edition_id) DO NOTHING",
        id,
        library,
        input.edition_id,
        input.ownership.as_str(),
        now,
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::Conflict(
            "this Edition is already in your Library".into(),
        ));
    }
    Ok((
        StatusCode::CREATED,
        Json(own_item(&state, library, id).await?),
    ))
}

/// List your Library Items.
///
/// Oldest first, with your private notes, which no one else ever receives.
#[utoipa::path(
    get,
    path = "/me/library/items",
    tag = "items",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "Your Library Items", body = Vec<OwnLibraryItem>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<OwnLibraryItem>>, ApiError> {
    let library = own_library(&state, &user).await?;
    Ok(Json(own_items(&state, library, None).await?))
}

/// A change to one of your items. Absent fields stay; `null` clears the
/// rating or the notes.
#[derive(Deserialize, ToSchema)]
pub struct UpdateItem {
    /// Move between Wishlist and owned. Not nullable.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Ownership>)]
    ownership: Option<Option<Ownership>>,
    /// 1 to 5, or null to clear.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<i16>)]
    rating: Option<Option<i16>>,
    /// Private text up to 20000 characters, or null to clear.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    notes: Option<Option<String>>,
}

/// Update one of your Library Items.
///
/// Move Wishlist to owned, set or clear the rating (1 to 5), set or clear the
/// private notes. Another User's item is a 404.
#[utoipa::path(
    patch,
    path = "/me/library/items/{id}",
    tag = "items",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = UpdateItem,
    responses(
        (status = 200, description = "The updated Library Item", body = OwnLibraryItem),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Rating outside 1 to 5, notes too long, or ownership null", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateItem>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    let ownership = match input.ownership {
        None => None,
        Some(None) => return Err(ApiError::Validation("ownership cannot be cleared".into())),
        Some(Some(o)) => Some(o.as_str()),
    };
    if input
        .rating
        .flatten()
        .is_some_and(|r| !(1..=5).contains(&r))
    {
        return Err(ApiError::Validation("rating must be 1 to 5".into()));
    }
    if input
        .notes
        .as_ref()
        .and_then(|n| n.as_deref())
        .is_some_and(|n| n.chars().count() > MAX_NOTES_CHARS)
    {
        return Err(ApiError::Validation(format!(
            "notes must be at most {MAX_NOTES_CHARS} characters"
        )));
    }
    let library = own_library(&state, &user).await?;
    let done = sqlx::query!(
        "UPDATE library_items SET
             ownership = COALESCE($3, ownership),
             rating = CASE WHEN $4 THEN $5 ELSE rating END,
             notes = CASE WHEN $6 THEN $7 ELSE notes END,
             updated_at = $8
         WHERE id = $1 AND library_id = $2",
        id,
        library,
        ownership,
        input.rating.is_some(),
        input.rating.flatten(),
        input.notes.is_some(),
        input.notes.flatten(),
        state.clock.now(),
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(own_item(&state, library, id).await?))
}

/// Remove one of your Library Items.
///
/// The Edition itself stays in the catalogue. Another User's item is a 404.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}",
    tag = "items",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 204, description = "The item is removed"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let library = own_library(&state, &user).await?;
    let done = sqlx::query!(
        "DELETE FROM library_items WHERE id = $1 AND library_id = $2",
        id,
        library
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
