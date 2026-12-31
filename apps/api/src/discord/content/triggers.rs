//! Triggers: keywords and the reply the bot posts when a message holds one.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    ContentWrite,
    scope::{Scope, Shown, replace_links},
};
use crate::discord::{posts::MESSAGE_CHARS, reactions::can_match};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::TriggerId,
    state::AppState,
    text,
};

const MIN_KEYWORD_CHARS: usize = crate::limits::KEYWORD_MIN_CHARS;
const MAX_KEYWORD_CHARS: usize = crate::limits::KEYWORD_MAX_CHARS;
const MAX_KEYWORDS: usize = crate::limits::KEYWORDS;

/// A Trigger as the bot holds it.
pub(crate) struct Cached {
    pub id: Uuid,
    pub keywords: Vec<String>,
    pub reply: String,
    pub shown: Shown,
}

/// The text is what a friend wrote.
impl std::fmt::Debug for Cached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Trigger")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Every Trigger, in an order that does not change: a pick among them is seeded.
pub(super) async fn cached(db: &PgPool) -> Result<Vec<Cached>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT t.id, t.keywords, t.reply, t.all_guilds,
                  ARRAY(SELECT g.discord_id FROM trigger_guilds l
                        JOIN guilds g ON g.id = l.guild_id
                        WHERE l.trigger_id = t.id) AS "discord_ids!"
           FROM triggers t ORDER BY t.id"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Cached {
            id: row.id,
            keywords: row.keywords,
            reply: row.reply,
            shown: Shown::new(row.all_guilds, row.discord_ids),
        })
        .collect())
}

/// Keywords and the reply the bot posts when a message holds one of them.
#[derive(Serialize, ToSchema)]
pub(crate) struct Trigger {
    id: Uuid,
    keywords: Vec<String>,
    reply: String,
    /// Whether it shows in every Guild.
    all_guilds: bool,
    /// The Guilds it shows in when not all of them. Empty with `all_guilds`
    /// false, it shows nowhere: its Guilds were deleted.
    guild_ids: Vec<Uuid>,
}

/// The only column list of a `Trigger`: `$tail` filters and orders `triggers t`.
macro_rules! trigger_query {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            Trigger,
            r#"SELECT t.id, t.keywords, t.reply, t.all_guilds,
                      ARRAY(SELECT l.guild_id FROM trigger_guilds l WHERE l.trigger_id = t.id
                            ORDER BY l.guild_id) AS "guild_ids!"
               FROM triggers t "# + $tail
            $(, $arg)*
        )
    };
}

/// A Trigger as an Admin writes it, whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TriggerInput {
    /// 1 to 20 words or phrases of 2 to 100 characters each, on one line,
    /// without a link or a custom emoji, which no message is read for.
    /// Trimmed; one given twice is kept once.
    keywords: Vec<String>,
    /// 1 to 2000 characters. Trimmed.
    reply: String,
    all_guilds: bool,
    /// At least one when `all_guilds` is false; ignored when it is true.
    guild_ids: Vec<Uuid>,
}

struct Written {
    keywords: Vec<String>,
    reply: String,
    scope: Scope,
}

impl TriggerInput {
    fn checked(self) -> Result<Written, ApiError> {
        let refused = || {
            ApiError::Validation(format!(
                "keywords must be 1 to {MAX_KEYWORDS}, each {MIN_KEYWORD_CHARS} to \
                 {MAX_KEYWORD_CHARS} characters on one line, without a link or a custom emoji"
            ))
        };
        let mut keywords: Vec<String> = Vec::new();
        for raw in &self.keywords {
            let keyword = text::typed(raw, MAX_KEYWORD_CHARS)
                .filter(|k| k.chars().count() >= MIN_KEYWORD_CHARS)
                .filter(|k| !k.chars().any(char::is_control))
                .filter(|k| can_match(k))
                .ok_or_else(refused)?;
            if !keywords.contains(&keyword) {
                keywords.push(keyword);
            }
        }
        if keywords.is_empty() || keywords.len() > MAX_KEYWORDS {
            return Err(refused());
        }
        let reply = text::typed(&self.reply, MESSAGE_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("reply must be 1 to {MESSAGE_CHARS} characters"))
        })?;
        Ok(Written {
            keywords,
            reply,
            scope: Scope::typed(self.all_guilds, self.guild_ids)?,
        })
    }
}

/// List every Trigger.
///
/// Admin only. By first keyword.
#[utoipa::path(
    get,
    operation_id = "list_triggers",
    path = "/discord/triggers",
    tag = "discord",
    responses((status = 200, description = "All Triggers", body = Vec<Trigger>))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Trigger>>, ApiError> {
    let triggers = trigger_query!("ORDER BY lower(t.keywords[1]), t.id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(triggers))
}

/// Create a Trigger.
///
/// Admin only. The bot has it at once.
#[utoipa::path(
    post,
    operation_id = "create_trigger",
    path = "/discord/triggers",
    tag = "discord",
    request_body = TriggerInput,
    responses(
        (status = 201, description = "The new Trigger", body = Trigger),
        (status = 422, description = "A keyword or reply that does not fit, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<TriggerInput>,
) -> Result<(StatusCode, Json<Trigger>), ApiError> {
    let new = input.checked()?;
    let id = TriggerId::new().get();
    let mut tx = ContentWrite::begin(&state).await?;
    sqlx::query!(
        "INSERT INTO triggers (id, keywords, reply, all_guilds, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        id,
        &new.keywords,
        new.reply,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    replace_links!(tx, "trigger_guilds", "trigger_id", id, &new.scope.guild_ids).await?;
    let trigger = trigger_query!("WHERE t.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(trigger)))
}

/// Replace a Trigger.
///
/// Admin only. Every field is taken from the body. The bot has it at once.
#[utoipa::path(
    put,
    operation_id = "replace_trigger",
    path = "/discord/triggers/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Trigger id")),
    request_body = TriggerInput,
    responses(
        (status = 200, description = "The Trigger as it is now", body = Trigger),
        (status = 404, description = "No Trigger with this id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A keyword or reply that does not fit, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn replace(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<TriggerId>,
    Json(input): Json<TriggerInput>,
) -> Result<Json<Trigger>, ApiError> {
    let new = input.checked()?;
    let id = id.get();
    let mut tx = ContentWrite::begin(&state).await?;
    // First: it holds the row, so two replacements cannot mix their Guilds.
    let done = sqlx::query!(
        "UPDATE triggers SET keywords = $2, reply = $3, all_guilds = $4, updated_at = $5
         WHERE id = $1",
        id,
        &new.keywords,
        new.reply,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    replace_links!(tx, "trigger_guilds", "trigger_id", id, &new.scope.guild_ids).await?;
    let trigger = trigger_query!("WHERE t.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(trigger))
}

/// Delete a Trigger for good.
///
/// Admin only.
#[utoipa::path(
    delete,
    operation_id = "delete_trigger",
    path = "/discord/triggers/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Trigger id")),
    responses(
        (status = 204, description = "The Trigger is deleted"),
        (status = 404, description = "No Trigger with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<TriggerId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = ContentWrite::begin(&state).await?;
    let done = sqlx::query!("DELETE FROM triggers WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
