//! Tags: the global list the Admin curates (name, spoiler flag, colour), their
//! application to your own Library Items, and Tag Suggestions.
//!
//! Deleting a Tag detaches it everywhere through the `item_tags` cascade.

use std::collections::HashMap;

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
    auth::{AdminUser, AuthUser, sessions::internal},
    error::ApiError,
    items::{self, ItemTag, OwnLibraryItem},
    openapi::Problem,
    state::AppState,
};

const MAX_NAME_CHARS: usize = 50;
const MAX_NOTE_CHARS: usize = 1_000;

/// A Tag on the global list.
#[derive(Serialize, ToSchema)]
pub struct Tag {
    id: Uuid,
    name: String,
    /// Clients blur spoiler Tags when other Users browse.
    is_spoiler: bool,
    /// `#rrggbb`.
    color: String,
}

/// The Tags of these Library Items, by item, alphabetical.
pub(crate) async fn for_items(
    db: &sqlx::PgPool,
    items: Vec<Uuid>,
) -> Result<HashMap<Uuid, Vec<ItemTag>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT it.library_item_id, t.id, t.name::text AS "name!", t.is_spoiler, t.color
           FROM item_tags it JOIN tags t ON t.id = it.tag_id
           WHERE it.library_item_id = ANY($1)
           ORDER BY t.name, t.id"#,
        &items,
    )
    .fetch_all(db)
    .await
    .map_err(internal)?;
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

fn clean_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::Validation(format!(
            "name must be 1 to {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name.to_string())
}

fn clean_color(raw: &str) -> Result<String, ApiError> {
    let c = raw.to_ascii_lowercase();
    let ok = c.len() == 7
        && c.starts_with('#')
        && c[1..].chars().all(|d| d.is_ascii_hexdigit());
    if !ok {
        return Err(ApiError::Validation("color must look like #rrggbb".into()));
    }
    Ok(c)
}

fn name_taken(e: sqlx::Error) -> ApiError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            ApiError::Conflict("a Tag with this name already exists".into())
        }
        _ => internal(e),
    }
}

/// Insert a Tag; a taken name (any case) is a conflict.
async fn insert(
    state: &AppState,
    name: &str,
    is_spoiler: bool,
    color: &str,
) -> Result<Tag, ApiError> {
    let r = sqlx::query!(
        r#"INSERT INTO tags (id, name, is_spoiler, color, created_at)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, name::text AS "name!", is_spoiler, color"#,
        Uuid::now_v7(),
        name,
        is_spoiler,
        color,
        state.clock.now(),
    )
    .fetch_one(&state.db)
    .await
    .map_err(name_taken)?;
    Ok(Tag {
        id: r.id,
        name: r.name,
        is_spoiler: r.is_spoiler,
        color: r.color,
    })
}

#[derive(Deserialize, ToSchema)]
pub struct NewTag {
    /// Unique ignoring case, up to 50 characters.
    name: String,
    is_spoiler: bool,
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
    security(("bearer" = []), ("cookie" = [])),
    request_body = NewTag,
    responses(
        (status = 201, description = "The new Tag", body = Tag),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<NewTag>,
) -> Result<(StatusCode, Json<Tag>), ApiError> {
    let name = clean_name(&input.name)?;
    let color = clean_color(&input.color)?;
    let tag = insert(&state, &name, input.is_spoiler, &color).await?;
    Ok((StatusCode::CREATED, Json(tag)))
}

/// List the Tags.
///
/// Every signed-in User, alphabetical.
#[utoipa::path(
    get,
    path = "/tags",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "The global Tag list", body = Vec<Tag>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list(_user: AuthUser, State(state): State<AppState>) -> Result<Json<Vec<Tag>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT id, name::text AS "name!", is_spoiler, color FROM tags ORDER BY name, id"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| Tag {
                id: r.id,
                name: r.name,
                is_spoiler: r.is_spoiler,
                color: r.color,
            })
            .collect(),
    ))
}

/// A change to a Tag; absent fields stay.
#[derive(Deserialize, ToSchema)]
pub struct UpdateTag {
    name: Option<String>,
    is_spoiler: Option<bool>,
    color: Option<String>,
}

/// Edit a Tag.
///
/// Admin only.
#[utoipa::path(
    patch,
    path = "/tags/{id}",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Tag id")),
    request_body = UpdateTag,
    responses(
        (status = 200, description = "The updated Tag", body = Tag),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Tag", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTag>,
) -> Result<Json<Tag>, ApiError> {
    let name = input.name.as_deref().map(clean_name).transpose()?;
    let color = input.color.as_deref().map(clean_color).transpose()?;
    let r = sqlx::query!(
        r#"UPDATE tags SET
               name = COALESCE($2, name),
               is_spoiler = COALESCE($3, is_spoiler),
               color = COALESCE($4, color),
               updated_at = $5
           WHERE id = $1
           RETURNING id, name::text AS "name!", is_spoiler, color"#,
        id,
        name,
        input.is_spoiler,
        color,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await
    .map_err(name_taken)?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(Tag {
        id: r.id,
        name: r.name,
        is_spoiler: r.is_spoiler,
        color: r.color,
    }))
}

/// Delete a Tag.
///
/// Admin only. The Tag is removed from every Library Item.
#[utoipa::path(
    delete,
    path = "/tags/{id}",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Tag id")),
    responses(
        (status = 204, description = "The Tag is gone, everywhere"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Tag", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!("DELETE FROM tags WHERE id = $1", id)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 404 unless `item` is one of the caller's own Library Items. Another User's
/// item answers exactly like a missing one.
async fn own_item_exists(state: &AppState, user: &AuthUser, item: Uuid) -> Result<Uuid, ApiError> {
    let library = items::own_library(state, user).await?;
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

/// Apply a Tag to one of your Library Items.
///
/// Idempotent. Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    put,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 200, description = "The item with its Tags", body = OwnLibraryItem),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library, or no such Tag", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn apply(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(Uuid, Uuid)>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    let library = own_item_exists(&state, &user, item).await?;
    let done = sqlx::query!(
        "INSERT INTO item_tags (library_item_id, tag_id)
         SELECT $1, id FROM tags WHERE id = $2
         ON CONFLICT DO NOTHING",
        item,
        tag
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        // Either already applied or no such Tag.
        let exists = sqlx::query_scalar!("SELECT id FROM tags WHERE id = $1", tag)
            .fetch_optional(&state.db)
            .await
            .map_err(internal)?;
        if exists.is_none() {
            return Err(ApiError::NotFound);
        }
    }
    Ok(Json(items::own_item(&state, library, item).await?))
}

/// Remove a Tag from one of your Library Items.
///
/// Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 204, description = "The Tag is no longer on the item"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library, or the Tag is not on it", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn detach(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    own_item_exists(&state, &user, item).await?;
    let done = sqlx::query!(
        "DELETE FROM item_tags WHERE library_item_id = $1 AND tag_id = $2",
        item,
        tag
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
