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
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit());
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
    db: &mut sqlx::PgConnection,
    now: OffsetDateTime,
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
        now,
    )
    .fetch_one(db)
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
pub async fn create_tag(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<NewTag>,
) -> Result<(StatusCode, Json<Tag>), ApiError> {
    let name = clean_name(&input.name)?;
    let color = clean_color(&input.color)?;
    let mut conn = state.db.acquire().await.map_err(internal)?;
    let tag = insert(
        &mut conn,
        state.clock.now(),
        &name,
        input.is_spoiler,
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
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "The global Tag list", body = Vec<Tag>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_tags(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Tag>>, ApiError> {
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
pub async fn update_tag(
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
pub async fn delete_tag(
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
pub async fn apply_tag(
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
pub async fn detach_tag(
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

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionStatus {
    Pending,
    Accepted,
    Rejected,
}

impl SuggestionStatus {
    fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "pending" => Ok(Self::Pending),
            "accepted" => Ok(Self::Accepted),
            "rejected" => Ok(Self::Rejected),
            other => Err(ApiError::Internal(format!("suggestion status {other:?}"))),
        }
    }
}

/// A User's request to add a Tag to the list.
#[derive(Serialize, ToSchema)]
pub struct TagSuggestion {
    id: Uuid,
    /// The User who suggested it.
    suggested_by: Uuid,
    name: String,
    note: Option<String>,
    status: SuggestionStatus,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

struct SuggestionRow {
    id: Uuid,
    suggested_by: Uuid,
    name: String,
    note: Option<String>,
    status: String,
    created_at: OffsetDateTime,
}

impl SuggestionRow {
    fn into_suggestion(self) -> Result<TagSuggestion, ApiError> {
        Ok(TagSuggestion {
            id: self.id,
            suggested_by: self.suggested_by,
            name: self.name,
            note: self.note,
            status: SuggestionStatus::parse(&self.status)?,
            created_at: self.created_at,
        })
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewSuggestion {
    /// Up to 50 characters.
    name: String,
    /// Optional context for the Admin, up to 1000 characters.
    note: Option<String>,
}

/// Suggest a Tag.
///
/// Any signed-in User. The Admin reviews it; there is no notification, check
/// its status with the list of your own Suggestions.
#[utoipa::path(
    post,
    path = "/tag-suggestions",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    request_body = NewSuggestion,
    responses(
        (status = 201, description = "The pending Suggestion", body = TagSuggestion),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or note", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn suggest_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<NewSuggestion>,
) -> Result<(StatusCode, Json<TagSuggestion>), ApiError> {
    let name = clean_name(&input.name)?;
    let note = input
        .note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
    {
        return Err(ApiError::Validation(format!(
            "note must be at most {MAX_NOTE_CHARS} characters"
        )));
    }
    let r = sqlx::query_as!(
        SuggestionRow,
        "INSERT INTO tag_suggestions (id, suggested_by, name, note, status, created_at)
         VALUES ($1, $2, $3, $4, 'pending', $5)
         RETURNING id, suggested_by, name, note, status, created_at",
        Uuid::now_v7(),
        user.id,
        name,
        note,
        state.clock.now(),
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(r.into_suggestion()?)))
}

/// List your Tag Suggestions.
///
/// Newest first, each with its status.
#[utoipa::path(
    get,
    path = "/me/tag-suggestions",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "Your Suggestions", body = Vec<TagSuggestion>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_own_suggestions(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<TagSuggestion>>, ApiError> {
    let rows = sqlx::query_as!(
        SuggestionRow,
        "SELECT id, suggested_by, name, note, status, created_at
         FROM tag_suggestions WHERE suggested_by = $1
         ORDER BY created_at DESC, id DESC",
        user.id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(SuggestionRow::into_suggestion)
            .collect::<Result<_, _>>()?,
    ))
}

/// List the pending Tag Suggestions.
///
/// Admin only. Oldest first.
#[utoipa::path(
    get,
    path = "/tag-suggestions",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    responses(
        (status = 200, description = "Pending Suggestions", body = Vec<TagSuggestion>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_pending_suggestions(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<TagSuggestion>>, ApiError> {
    let rows = sqlx::query_as!(
        SuggestionRow,
        "SELECT id, suggested_by, name, note, status, created_at
         FROM tag_suggestions WHERE status = 'pending'
         ORDER BY created_at, id"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(SuggestionRow::into_suggestion)
            .collect::<Result<_, _>>()?,
    ))
}

/// How to turn a Suggestion into a Tag; every field is optional.
#[derive(Deserialize, ToSchema)]
pub struct AcceptSuggestion {
    /// Replaces the suggested name.
    name: Option<String>,
    /// Defaults to false.
    is_spoiler: Option<bool>,
    /// `#rrggbb`, defaults to grey.
    color: Option<String>,
}

const DEFAULT_COLOR: &str = "#808080";

/// Mark a pending Suggestion decided; 409 when it already was, 404 when missing.
async fn decide(
    db: &mut sqlx::PgConnection,
    id: Uuid,
    status: &str,
    now: OffsetDateTime,
) -> Result<SuggestionRow, ApiError> {
    let decided = sqlx::query_as!(
        SuggestionRow,
        "UPDATE tag_suggestions SET status = $2, decided_at = $3
         WHERE id = $1 AND status = 'pending'
         RETURNING id, suggested_by, name, note, status, created_at",
        id,
        status,
        now,
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(internal)?;
    if let Some(row) = decided {
        return Ok(row);
    }
    let exists = sqlx::query_scalar!("SELECT id FROM tag_suggestions WHERE id = $1", id)
        .fetch_optional(&mut *db)
        .await
        .map_err(internal)?;
    match exists {
        Some(_) => Err(ApiError::Conflict(
            "this Suggestion is already decided".into(),
        )),
        None => Err(ApiError::NotFound),
    }
}

/// Accept a Tag Suggestion.
///
/// Admin only. Creates the Tag, optionally under an edited name; it is not
/// applied to anything and nobody is notified. A name that already exists is
/// a conflict and the Suggestion stays pending.
#[utoipa::path(
    post,
    path = "/tag-suggestions/{id}/accept",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Tag Suggestion id")),
    request_body(content = Option<AcceptSuggestion>, description = "Optional edits; the body may be omitted"),
    responses(
        (status = 201, description = "The new Tag", body = Tag),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Suggestion", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already decided, or a Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn accept_suggestion(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    body: Option<Json<AcceptSuggestion>>,
) -> Result<(StatusCode, Json<Tag>), ApiError> {
    let edits = body.map(|Json(b)| b);
    let color = edits
        .as_ref()
        .and_then(|e| e.color.as_deref())
        .map(clean_color)
        .transpose()?
        .unwrap_or_else(|| DEFAULT_COLOR.to_string());
    let edited_name = edits
        .as_ref()
        .and_then(|e| e.name.as_deref())
        .map(clean_name)
        .transpose()?;
    let now = state.clock.now();
    let mut tx = state.db.begin().await.map_err(internal)?;
    let suggestion = decide(&mut tx, id, "accepted", now).await?;
    let name = edited_name.unwrap_or(suggestion.name);
    let is_spoiler = edits.and_then(|e| e.is_spoiler).unwrap_or(false);
    let tag = insert(&mut tx, now, &name, is_spoiler, &color).await?;
    tx.commit().await.map_err(internal)?;
    Ok((StatusCode::CREATED, Json(tag)))
}

/// Reject a Tag Suggestion.
///
/// Admin only. Nobody is notified; the suggester sees the new status.
#[utoipa::path(
    post,
    path = "/tag-suggestions/{id}/reject",
    tag = "tags",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Tag Suggestion id")),
    responses(
        (status = 200, description = "The rejected Suggestion", body = TagSuggestion),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Suggestion", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already decided", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn reject_suggestion(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<TagSuggestion>, ApiError> {
    let mut conn = state.db.acquire().await.map_err(internal)?;
    let row = decide(&mut conn, id, "rejected", state.clock.now()).await?;
    let mut s = row.into_suggestion()?;
    s.status = SuggestionStatus::Rejected;
    Ok(Json(s))
}
