//! Tags: the global list the Admin curates (name, spoiler flag, Mood marker,
//! colour) and their application to your own Library Items. Users ask for new Tags
//! through [`suggestions`].
//!
//! Deleting a Tag detaches it everywhere through the `item_tags` cascade.

pub(crate) mod suggestions;

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser},
    error::{self, ApiError, Problem},
    extract::{Json, Path},
    ids::{LibraryItemId, TagId},
    items::{self, OwnLibraryItem},
    state::AppState,
};

const MAX_NAME_CHARS: usize = 50;

/// A Tag on the global list, or applied to a Library Item.
#[derive(Serialize, ToSchema)]
pub(crate) struct Tag {
    id: Uuid,
    name: String,
    /// Clients blur spoiler Tags when other Users browse.
    is_spoiler: bool,
    /// A Mood says how a book feels; clients show Moods apart.
    is_mood: bool,
    /// `#rrggbb`.
    color: String,
}

/// A query whose rows are `$target`, with the Tag columns of `tags t` between
/// `$before` and `$after`: the one place that maps the table to [`Tag`].
macro_rules! tag_query {
    ($target:ident, $before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            $target,
            $before + r#" t.id, t.name::text AS "name!", t.is_spoiler, t.is_mood, t.color "# + $after,
            $($arg),*
        )
    };
}

/// A Tag applied to one of some items.
struct AppliedTag {
    library_item_id: Uuid,
    id: Uuid,
    name: String,
    is_spoiler: bool,
    is_mood: bool,
    color: String,
}

/// The Tags (alphabetical) of some Library Items, by item.
pub(crate) async fn of_items(
    db: &sqlx::PgPool,
    items: &[Uuid],
) -> Result<HashMap<Uuid, Vec<Tag>>, ApiError> {
    let rows = tag_query!(
        AppliedTag,
        "SELECT it.library_item_id,",
        "FROM item_tags it JOIN tags t ON t.id = it.tag_id
         WHERE it.library_item_id = ANY($1)
         ORDER BY t.name, t.id",
        items,
    )
    .fetch_all(db)
    .await?;
    let mut by_item: HashMap<Uuid, Vec<Tag>> = HashMap::new();
    for r in rows {
        by_item.entry(r.library_item_id).or_default().push(Tag {
            id: r.id,
            name: r.name,
            is_spoiler: r.is_spoiler,
            is_mood: r.is_mood,
            color: r.color,
        });
    }
    Ok(by_item)
}

pub(super) fn clean_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::Validation(format!(
            "name must be 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_string())
}

pub(super) fn clean_color(raw: &str) -> Result<String, ApiError> {
    let c = raw.to_ascii_lowercase();
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit());
    if !ok {
        return Err(ApiError::Validation("color must look like #rrggbb".into()));
    }
    Ok(c)
}

/// A taken name (any case) is a conflict, for insert and rename alike.
fn name_taken() -> impl Fn(sqlx::Error) -> ApiError {
    error::taken("tags_name_key", "a Tag with this name already exists")
}

/// Insert a Tag; a taken name (any case) is a conflict.
pub(super) async fn insert(
    db: &mut sqlx::PgConnection,
    now: OffsetDateTime,
    name: &str,
    is_spoiler: bool,
    is_mood: bool,
    color: &str,
) -> Result<Tag, ApiError> {
    tag_query!(
        Tag,
        "INSERT INTO tags AS t (id, name, is_spoiler, is_mood, color, created_at)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING",
        "",
        Uuid::now_v7(),
        name,
        is_spoiler,
        is_mood,
        color,
        now,
    )
    .fetch_one(db)
    .await
    .map_err(name_taken())
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewTag {
    /// Unique ignoring case, up to 50 characters.
    name: String,
    is_spoiler: bool,
    /// Defaults to false.
    #[serde(default)]
    is_mood: bool,
    /// `#rrggbb`.
    color: String,
}

/// Create a Tag.
///
/// Admin only. The name is unique ignoring case.
#[utoipa::path(
    post,
    path = "/tags",
    tag = "tags",
    request_body = NewTag,
    responses(
        (status = 201, description = "The new Tag", body = Tag),
        (status = 409, description = "A Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_tag(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<NewTag>,
) -> Result<(StatusCode, Json<Tag>), ApiError> {
    let name = clean_name(&input.name)?;
    let color = clean_color(&input.color)?;
    let mut conn = state.db.acquire().await?;
    let tag = insert(
        &mut conn,
        state.clock.now(),
        &name,
        input.is_spoiler,
        input.is_mood,
        &color,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(tag)))
}

/// List the Tags.
///
/// Every signed-in User, alphabetical.
#[utoipa::path(
    get,
    path = "/tags",
    tag = "tags",
    responses(
        (status = 200, description = "The global Tag list", body = Vec<Tag>),
    )
)]
pub(crate) async fn list_tags(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Tag>>, ApiError> {
    let tags = tag_query!(Tag, "SELECT", "FROM tags t ORDER BY t.name, t.id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(tags))
}

/// A change to a Tag; absent fields stay.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateTag {
    name: Option<String>,
    is_spoiler: Option<bool>,
    is_mood: Option<bool>,
    color: Option<String>,
}

/// Edit a Tag.
///
/// Admin only.
#[utoipa::path(
    patch,
    path = "/tags/{id}",
    tag = "tags",
    params(("id" = Uuid, Path, description = "Tag id")),
    request_body = UpdateTag,
    responses(
        (status = 200, description = "The updated Tag", body = Tag),
        (status = 404, description = "No such Tag", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_tag(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<TagId>,
    Json(input): Json<UpdateTag>,
) -> Result<Json<Tag>, ApiError> {
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let color = input.color.as_deref().map(clean_color).transpose()?;
    let tag = tag_query!(
        Tag,
        "UPDATE tags t SET
             name = COALESCE($2, t.name),
             is_spoiler = COALESCE($3, t.is_spoiler),
             is_mood = COALESCE($4, t.is_mood),
             color = COALESCE($5, t.color),
             updated_at = $6
         WHERE t.id = $1
         RETURNING",
        "",
        id.get(),
        name,
        input.is_spoiler,
        input.is_mood,
        color,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await
    .map_err(name_taken())?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(tag))
}

/// Delete a Tag.
///
/// Admin only. The Tag is removed from every Library Item.
#[utoipa::path(
    delete,
    path = "/tags/{id}",
    tag = "tags",
    params(("id" = Uuid, Path, description = "Tag id")),
    responses(
        (status = 204, description = "The Tag is gone, everywhere"),
        (status = 404, description = "No such Tag", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete_tag(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<TagId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!("DELETE FROM tags WHERE id = $1", id.get())
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Apply a Tag to one of your Library Items.
///
/// Idempotent. Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    put,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 200, description = "The item with its Tags", body = OwnLibraryItem),
        (status = 404, description = "No such item in your Library, or no such Tag", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn apply_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(LibraryItemId, TagId)>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    // Applying it twice still touches a row, so no row means no such item in
    // the caller's Library, or no such Tag.
    let done = sqlx::query!(
        "INSERT INTO item_tags (library_item_id, tag_id)
         SELECT i.id, t.id
         FROM library_items i
         JOIN tags t ON t.id = $2
         WHERE i.id = $1 AND i.user_id = $3
         ON CONFLICT (library_item_id, tag_id) DO UPDATE SET tag_id = EXCLUDED.tag_id",
        item.get(),
        tag.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(items::own_item(&state.db, user.id, item).await?))
}

/// Remove a Tag from one of your Library Items.
///
/// Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 204, description = "The Tag is no longer on the item"),
        (status = 404, description = "No such item in your Library, or the Tag is not on it", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn detach_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(LibraryItemId, TagId)>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM item_tags it USING library_items i
         WHERE it.library_item_id = $1 AND it.tag_id = $2
           AND i.id = it.library_item_id AND i.user_id = $3",
        item.get(),
        tag.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
