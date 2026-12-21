//! Library Items: one Edition in one Library, owned or on the Wishlist, with
//! the owner's rating and private notes.
//!
//! Two shapes leave this module. [`LibraryItemView`] is what any viewer gets
//! and has no notes field at all; its query never selects the column.
//! [`OwnLibraryItem`] adds the notes and is only built for the owner. The viewer's
//! shape is read for a Library that `libraries::read` let the caller see; the
//! owner's shape and every write name the owner in their own WHERE clause.

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::{self, Edition, present},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{EditionId, LibraryItemId, UserId},
    state::AppState,
};

const MAX_NOTES_CHARS: usize = 20_000;

// Where a Library Item stands, derived from its latest Reading (see `readings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ReadingStatus {
    NotStarted,
    Reading,
    Finished,
    /// The latest Reading was abandoned (did not finish).
    Abandoned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Ownership {
    Owned,
    /// Wanted but not owned yet.
    Wishlist,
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

/// The Editions and the Tags (alphabetical) of some items, by Edition and item.
async fn details(
    db: &sqlx::PgPool,
    items: &[Uuid],
    editions: &[Uuid],
) -> Result<(HashMap<Uuid, Edition>, HashMap<Uuid, Vec<ItemTag>>), ApiError> {
    tokio::try_join!(editions::by_ids(db, editions), tags_of(db, items))
}

async fn tags_of(
    db: &sqlx::PgPool,
    items: &[Uuid],
) -> Result<HashMap<Uuid, Vec<ItemTag>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT it.library_item_id, t.id, t.name::text AS "name!", t.is_spoiler, t.color
           FROM item_tags it JOIN tags t ON t.id = it.tag_id
           WHERE it.library_item_id = ANY($1)
           ORDER BY t.name, t.id"#,
        items,
    )
    .fetch_all(db)
    .await?;
    let mut by_item: HashMap<Uuid, Vec<ItemTag>> = HashMap::new();
    for r in rows {
        by_item.entry(r.library_item_id).or_default().push(ItemTag {
            id: r.id,
            name: r.name,
            is_spoiler: r.is_spoiler,
            color: r.color,
        });
    }
    Ok(by_item)
}

fn take_edition(editions: &mut HashMap<Uuid, Edition>, id: Uuid) -> Result<Edition, ApiError> {
    let gone = || ApiError::Internal(anyhow::anyhow!("item refers to a missing Edition"));
    editions.remove(&id).ok_or_else(gone)
}

/// The items of a Library the caller has already been allowed to see, in the
/// viewer's shape. There is deliberately no notes column here.
pub async fn view_items(
    db: &sqlx::PgPool,
    library_id: Uuid,
) -> Result<Vec<LibraryItemView>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.edition_id, i.ownership AS "ownership: Ownership", i.rating,
                  s.status AS "reading_status!: ReadingStatus"
           FROM library_items i
           JOIN library_item_reading_status s ON s.library_item_id = i.id
           WHERE i.library_id = $1
           ORDER BY i.created_at, i.id"#,
        library_id,
    )
    .fetch_all(db)
    .await?;
    let (ids, edition_ids): (Vec<_>, Vec<_>) = rows.iter().map(|r| (r.id, r.edition_id)).unzip();
    let (mut editions, mut tags) = details(db, &ids, &edition_ids).await?;
    rows.into_iter()
        .map(|r| {
            Ok(LibraryItemView {
                id: r.id,
                edition: take_edition(&mut editions, r.edition_id)?.for_viewer(),
                ownership: r.ownership,
                reading_status: r.reading_status,
                rating: r.rating,
                tags: tags.remove(&r.id).unwrap_or_default(),
            })
        })
        .collect()
}

/// The usual 404 unless `item` is in `user`'s Library. Another User's item
/// answers exactly like a missing one. Only for reads that could not tell "no
/// rows" from "not yours"; a write puts the owner in its own WHERE clause.
pub(crate) async fn require_own_item(
    db: &sqlx::PgPool,
    user: UserId,
    item: LibraryItemId,
) -> Result<(), ApiError> {
    sqlx::query_scalar!(
        "SELECT i.id FROM library_items i JOIN libraries l ON l.id = i.library_id
         WHERE i.id = $1 AND l.user_id = $2",
        item.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?
    .map(|_| ())
    .ok_or(ApiError::NotFound)
}

/// `user`'s own items (with notes), all of them or just `item`.
async fn own_items(
    db: &sqlx::PgPool,
    user: UserId,
    item: Option<LibraryItemId>,
) -> Result<Vec<OwnLibraryItem>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT i.id, i.edition_id, i.ownership AS "ownership: Ownership", i.rating,
                  i.notes, i.created_at, s.status AS "reading_status!: ReadingStatus"
           FROM library_items i
           JOIN libraries l ON l.id = i.library_id
           JOIN library_item_reading_status s ON s.library_item_id = i.id
           WHERE l.user_id = $1 AND ($2::uuid IS NULL OR i.id = $2)
           ORDER BY i.created_at, i.id"#,
        user.get(),
        item.map(LibraryItemId::get),
    )
    .fetch_all(db)
    .await?;
    let (ids, edition_ids): (Vec<_>, Vec<_>) = rows.iter().map(|r| (r.id, r.edition_id)).unzip();
    let (mut editions, mut tags) = details(db, &ids, &edition_ids).await?;
    rows.into_iter()
        .map(|r| {
            Ok(OwnLibraryItem {
                id: r.id,
                edition: take_edition(&mut editions, r.edition_id)?,
                ownership: r.ownership,
                reading_status: r.reading_status,
                rating: r.rating,
                notes: r.notes,
                tags: tags.remove(&r.id).unwrap_or_default(),
                created_at: r.created_at,
            })
        })
        .collect()
}

pub(crate) async fn own_item(
    db: &sqlx::PgPool,
    user: UserId,
    item: LibraryItemId,
) -> Result<OwnLibraryItem, ApiError> {
    own_items(db, user, Some(item))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddItem {
    /// A shared Edition, or one of your own manual Editions.
    #[schema(value_type = Uuid)]
    edition_id: EditionId,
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
    request_body = AddItem,
    responses(
        (status = 201, description = "The new Library Item", body = OwnLibraryItem),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Edition is already in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Unknown ownership", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn add(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<AddItem>,
) -> Result<(StatusCode, Json<OwnLibraryItem>), ApiError> {
    editions::visible(&state.db, user.id, input.edition_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let id = LibraryItemId::new();
    let now = state.clock.now();
    let inserted = sqlx::query!(
        "INSERT INTO library_items (id, library_id, edition_id, ownership, created_at, updated_at)
         SELECT $1, l.id, $3, $4, $5, $5 FROM libraries l WHERE l.user_id = $2
         ON CONFLICT (library_id, edition_id) DO NOTHING",
        id.get(),
        user.id.get(),
        input.edition_id.get(),
        input.ownership as Ownership,
        now,
    )
    .execute(&state.db)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::Conflict(
            "this Edition is already in your Library".into(),
        ));
    }
    Ok((
        StatusCode::CREATED,
        Json(own_item(&state.db, user.id, id).await?),
    ))
}

/// List your Library Items.
///
/// Oldest first, with your private notes, which no one else ever receives.
#[utoipa::path(
    get,
    path = "/me/library/items",
    tag = "items",
    responses(
        (status = 200, description = "Your Library Items", body = Vec<OwnLibraryItem>),
    )
)]
pub async fn list_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<OwnLibraryItem>>, ApiError> {
    Ok(Json(own_items(&state.db, user.id, None).await?))
}

/// A change to one of your items. Absent fields stay; `null` clears the
/// rating or the notes.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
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
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = UpdateItem,
    responses(
        (status = 200, description = "The updated Library Item", body = OwnLibraryItem),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Rating outside 1 to 5, notes too long, or ownership null", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryItemId>,
    Json(input): Json<UpdateItem>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    let ownership = match input.ownership {
        None => None,
        Some(None) => return Err(ApiError::Validation("ownership cannot be cleared".into())),
        Some(Some(o)) => Some(o),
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
    let done = sqlx::query!(
        "UPDATE library_items i SET
             ownership = COALESCE($3, ownership),
             rating = CASE WHEN $4 THEN $5 ELSE rating END,
             notes = CASE WHEN $6 THEN $7 ELSE notes END,
             updated_at = $8
         FROM libraries l
         WHERE i.id = $1 AND l.id = i.library_id AND l.user_id = $2",
        id.get(),
        user.id.get(),
        ownership as Option<Ownership>,
        input.rating.is_some(),
        input.rating.flatten(),
        input.notes.is_some(),
        input.notes.flatten(),
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(own_item(&state.db, user.id, id).await?))
}

/// Remove one of your Library Items.
///
/// The Edition itself stays in the catalogue. Another User's item is a 404.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}",
    tag = "items",
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 204, description = "The item is removed"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryItemId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM library_items i USING libraries l
         WHERE i.id = $1 AND l.id = i.library_id AND l.user_id = $2",
        id.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
