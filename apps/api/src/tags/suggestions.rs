//! Tag Suggestions: a User asks for a Tag that is not on the list, and an
//! Admin accepts it (the Tag is created, possibly under another name) or
//! rejects it. Each Suggestion is decided once.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{NewTag, Tag, clean_color, clean_name, insert};
use crate::{
    auth::{AdminUser, AuthUser},
    error::{ApiError, Problem},
    extract::{Json, Path},
    state::AppState,
};

const MAX_NOTE_CHARS: usize = crate::limits::TAG_NOTE_CHARS;

#[derive(Debug, Clone, Copy, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum SuggestionStatus {
    Pending,
    Accepted,
    Rejected,
}

/// A User's request to add a Tag to the list.
#[derive(Serialize, ToSchema)]
pub(crate) struct TagSuggestion {
    id: Uuid,
    /// The User who suggested it.
    suggested_by: Uuid,
    name: String,
    note: Option<String>,
    status: SuggestionStatus,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewSuggestion {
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
    request_body = NewSuggestion,
    responses(
        (status = 201, description = "The pending Suggestion", body = TagSuggestion),
        (status = 422, description = "Invalid name or note", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn suggest_tag(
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
    let suggestion = sqlx::query_as!(
        TagSuggestion,
        r#"INSERT INTO tag_suggestions (id, suggested_by, name, note, status, created_at)
         VALUES ($1, $2, $3, $4, 'pending', $5)
         RETURNING id, suggested_by, name, note, status AS "status: SuggestionStatus", created_at"#,
        Uuid::now_v7(),
        user.id.get(),
        name,
        note,
        state.clock.now(),
    )
    .fetch_one(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(suggestion)))
}

/// List your Tag Suggestions.
///
/// Newest first, each with its status.
#[utoipa::path(
    get,
    path = "/me/tag-suggestions",
    tag = "tags",
    responses(
        (status = 200, description = "Your Suggestions", body = Vec<TagSuggestion>),
    )
)]
pub(crate) async fn list_own_suggestions(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<TagSuggestion>>, ApiError> {
    let rows = sqlx::query_as!(
        TagSuggestion,
        r#"SELECT id, suggested_by, name, note, status AS "status: SuggestionStatus", created_at
         FROM tag_suggestions WHERE suggested_by = $1
         ORDER BY created_at DESC, id DESC"#,
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

/// List the pending Tag Suggestions.
///
/// Admin only. Oldest first.
#[utoipa::path(
    get,
    path = "/tag-suggestions",
    tag = "tags",
    responses(
        (status = 200, description = "Pending Suggestions", body = Vec<TagSuggestion>),
    )
)]
pub(crate) async fn list_pending_suggestions(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<TagSuggestion>>, ApiError> {
    let rows = sqlx::query_as!(
        TagSuggestion,
        r#"SELECT id, suggested_by, name, note, status AS "status: SuggestionStatus", created_at
         FROM tag_suggestions WHERE status = 'pending'
         ORDER BY created_at, id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

/// How to turn a Suggestion into a Tag; every field is optional.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AcceptSuggestion {
    /// Replaces the suggested name.
    name: Option<String>,
    /// Defaults to false.
    is_spoiler: Option<bool>,
    /// Defaults to false.
    is_mood: Option<bool>,
    /// `#rrggbb`, defaults to grey.
    color: Option<String>,
}

const DEFAULT_COLOR: &str = "#808080";

/// Mark a pending Suggestion decided; 409 when it already was, 404 when missing.
async fn decide(
    db: &mut sqlx::PgConnection,
    id: Uuid,
    status: SuggestionStatus,
    now: OffsetDateTime,
) -> Result<TagSuggestion, ApiError> {
    let decided = sqlx::query_as!(
        TagSuggestion,
        r#"UPDATE tag_suggestions SET status = $2, decided_at = $3
         WHERE id = $1 AND status = 'pending'
         RETURNING id, suggested_by, name, note, status AS "status: SuggestionStatus", created_at"#,
        id,
        status as SuggestionStatus,
        now,
    )
    .fetch_optional(&mut *db)
    .await?;
    if let Some(row) = decided {
        return Ok(row);
    }
    let exists = sqlx::query_scalar!("SELECT id FROM tag_suggestions WHERE id = $1", id)
        .fetch_optional(&mut *db)
        .await?;
    match exists {
        Some(_) => Err(ApiError::AlreadyDecided(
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
    params(("id" = Uuid, Path, description = "Tag Suggestion id")),
    request_body(content = Option<AcceptSuggestion>, description = "Optional edits; the body may be omitted"),
    responses(
        (status = 201, description = "The new Tag", body = Tag),
        (status = 404, description = "No such Suggestion", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already decided, or a Tag with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid name or colour", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn accept_suggestion(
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
    let mut tx = state.db.begin().await?;
    let suggestion = decide(&mut tx, id, SuggestionStatus::Accepted, now).await?;
    let name = edited_name.unwrap_or(suggestion.name);
    let is_spoiler = edits.as_ref().and_then(|e| e.is_spoiler).unwrap_or(false);
    let is_mood = edits.and_then(|e| e.is_mood).unwrap_or(false);
    let new = NewTag {
        name,
        is_spoiler,
        is_mood,
        color,
    };
    let tag = insert(&mut tx, now, &new).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(tag)))
}

/// Reject a Tag Suggestion.
///
/// Admin only. Nobody is notified; the suggester sees the new status.
#[utoipa::path(
    post,
    path = "/tag-suggestions/{id}/reject",
    tag = "tags",
    params(("id" = Uuid, Path, description = "Tag Suggestion id")),
    responses(
        (status = 200, description = "The rejected Suggestion", body = TagSuggestion),
        (status = 404, description = "No such Suggestion", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already decided", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn reject_suggestion(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<TagSuggestion>, ApiError> {
    let mut conn = state.db.acquire().await?;
    let rejected = SuggestionStatus::Rejected;
    Ok(Json(
        decide(&mut conn, id, rejected, state.clock.now()).await?,
    ))
}
