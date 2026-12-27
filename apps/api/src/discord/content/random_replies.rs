//! Random replies: what the bot now and then posts after a message.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    changed,
    scope::{Scope, Shown, replace_links},
};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::RandomReplyId,
    state::AppState,
    text,
};

/// A Discord message holds no more.
const MAX_REPLY_CHARS: usize = 2000;

/// A Random reply as the bot holds it.
pub(crate) struct Cached {
    pub id: Uuid,
    pub reply: String,
    pub shown: Shown,
}

/// The text is what a friend wrote.
impl std::fmt::Debug for Cached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RandomReply")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Every Random reply, in an order that does not change: a pick among them is
/// seeded.
pub(super) async fn cached(db: &PgPool) -> Result<Vec<Cached>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.id, r.reply, r.all_guilds,
                  ARRAY(SELECT g.discord_id FROM random_reply_guilds l
                        JOIN guilds g ON g.id = l.guild_id
                        WHERE l.random_reply_id = r.id) AS "discord_ids!"
           FROM random_replies r ORDER BY r.id"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Cached {
            id: row.id,
            reply: row.reply,
            shown: Shown::new(row.all_guilds, row.discord_ids),
        })
        .collect())
}

/// A reply the bot now and then posts after a message.
#[derive(Serialize, ToSchema)]
pub(crate) struct RandomReply {
    id: Uuid,
    reply: String,
    /// Whether it shows in every Guild.
    all_guilds: bool,
    /// The Guilds it shows in when not all of them. Empty with `all_guilds`
    /// false, it shows nowhere: its Guilds were deleted.
    guild_ids: Vec<Uuid>,
}

/// The only column list of a `RandomReply`: `$tail` filters and orders
/// `random_replies r`.
macro_rules! random_reply_query {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            RandomReply,
            r#"SELECT r.id, r.reply, r.all_guilds,
                      ARRAY(SELECT l.guild_id FROM random_reply_guilds l
                            WHERE l.random_reply_id = r.id
                            ORDER BY l.guild_id) AS "guild_ids!"
               FROM random_replies r "# + $tail
            $(, $arg)*
        )
    };
}

/// A Random reply as an Admin writes it, whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RandomReplyInput {
    /// 1 to 2000 characters. Trimmed.
    reply: String,
    all_guilds: bool,
    /// At least one when `all_guilds` is false; ignored when it is true.
    guild_ids: Vec<Uuid>,
}

struct Written {
    reply: String,
    scope: Scope,
}

impl RandomReplyInput {
    fn checked(self) -> Result<Written, ApiError> {
        let reply = text::typed(&self.reply, MAX_REPLY_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("reply must be 1 to {MAX_REPLY_CHARS} characters"))
        })?;
        Ok(Written {
            reply,
            scope: Scope::typed(self.all_guilds, self.guild_ids)?,
        })
    }
}

/// List every Random reply.
///
/// Admin only. By text.
#[utoipa::path(
    get,
    operation_id = "list_random_replies",
    path = "/discord/random-replies",
    tag = "discord",
    responses((status = 200, description = "All Random replies", body = Vec<RandomReply>))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<RandomReply>>, ApiError> {
    let replies = random_reply_query!("ORDER BY lower(r.reply), r.id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(replies))
}

/// Create a Random reply.
///
/// Admin only. The bot has it at once.
#[utoipa::path(
    post,
    operation_id = "create_random_reply",
    path = "/discord/random-replies",
    tag = "discord",
    request_body = RandomReplyInput,
    responses(
        (status = 201, description = "The new Random reply", body = RandomReply),
        (status = 422, description = "A reply that does not fit, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<RandomReplyInput>,
) -> Result<(StatusCode, Json<RandomReply>), ApiError> {
    let new = input.checked()?;
    let id = RandomReplyId::new().get();
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "INSERT INTO random_replies (id, reply, all_guilds, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $4)",
        id,
        new.reply,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    replace_links!(
        tx,
        "random_reply_guilds",
        "random_reply_id",
        id,
        &new.scope.guild_ids
    )
    .await?;
    let reply = random_reply_query!("WHERE r.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    changed(&state).await;
    Ok((StatusCode::CREATED, Json(reply)))
}

/// Replace a Random reply.
///
/// Admin only. Every field is taken from the body. The bot has it at once.
#[utoipa::path(
    put,
    operation_id = "replace_random_reply",
    path = "/discord/random-replies/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Random reply id")),
    request_body = RandomReplyInput,
    responses(
        (status = 200, description = "The Random reply as it is now", body = RandomReply),
        (status = 404, description = "No Random reply with this id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A reply that does not fit, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn replace(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<RandomReplyId>,
    Json(input): Json<RandomReplyInput>,
) -> Result<Json<RandomReply>, ApiError> {
    let new = input.checked()?;
    let id = id.get();
    let mut tx = state.db.begin().await?;
    // First: it holds the row, so two replacements cannot mix their Guilds.
    let done = sqlx::query!(
        "UPDATE random_replies SET reply = $2, all_guilds = $3, updated_at = $4
         WHERE id = $1",
        id,
        new.reply,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    replace_links!(
        tx,
        "random_reply_guilds",
        "random_reply_id",
        id,
        &new.scope.guild_ids
    )
    .await?;
    let reply = random_reply_query!("WHERE r.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    changed(&state).await;
    Ok(Json(reply))
}

/// Delete a Random reply for good.
///
/// Admin only.
#[utoipa::path(
    delete,
    operation_id = "delete_random_reply",
    path = "/discord/random-replies/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Random reply id")),
    responses(
        (status = 204, description = "The Random reply is deleted"),
        (status = 404, description = "No Random reply with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<RandomReplyId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!("DELETE FROM random_replies WHERE id = $1", id.get())
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    changed(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
