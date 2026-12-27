//! Command replies: what the bot answers `/cry`, `/meow` and `/fart` with. The
//! commands themselves are declared in `reply_commands`.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    changed, reply_commands,
    scope::{Scope, Shown, replace_links},
};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::CommandReplyId,
    state::AppState,
    text,
};

/// A Discord message holds no more.
const MAX_REPLY_CHARS: usize = 2000;

/// A Command reply as the bot holds it.
pub(crate) struct Cached {
    pub id: Uuid,
    pub command: String,
    pub reply: String,
    pub shown: Shown,
}

/// The text is what a friend wrote.
impl std::fmt::Debug for Cached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandReply")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Every Command reply. One of a command this binary does not know is never
/// asked for.
pub(super) async fn cached(db: &PgPool) -> Result<Vec<Cached>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.id, r.command, r.reply, r.all_guilds,
                  ARRAY(SELECT g.discord_id FROM command_reply_guilds l
                        JOIN guilds g ON g.id = l.guild_id
                        WHERE l.command_reply_id = r.id) AS "discord_ids!"
           FROM command_replies r ORDER BY r.id"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Cached {
            id: row.id,
            command: row.command,
            reply: row.reply,
            shown: Shown::new(row.all_guilds, row.discord_ids),
        })
        .collect())
}

/// One of the texts a command answers with.
#[derive(Serialize, ToSchema)]
pub(crate) struct CommandReply {
    id: Uuid,
    /// The command's name, without the slash.
    command: String,
    reply: String,
    /// Whether it shows in every Guild.
    all_guilds: bool,
    /// The Guilds it shows in when not all of them. Empty with `all_guilds`
    /// false, it shows nowhere: its Guilds were deleted.
    guild_ids: Vec<Uuid>,
}

/// A command that answers with one of its replies.
#[derive(Serialize, ToSchema)]
pub(crate) struct ReplyCommand {
    /// Without the slash.
    name: &'static str,
    /// What it does, in French.
    fr: &'static str,
    /// What it does, in English.
    en: &'static str,
}

/// The replies, and the commands that can have them.
#[derive(Serialize, ToSchema)]
pub(crate) struct CommandReplyList {
    /// Every command that takes replies, those with none included.
    commands: Vec<ReplyCommand>,
    /// By command, oldest first.
    replies: Vec<CommandReply>,
}

/// The only column list of a `CommandReply`: `$tail` filters and orders
/// `command_replies r`.
macro_rules! reply_query {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            CommandReply,
            r#"SELECT r.id, r.command, r.reply, r.all_guilds,
                      ARRAY(SELECT l.guild_id FROM command_reply_guilds l
                            WHERE l.command_reply_id = r.id
                            ORDER BY l.guild_id) AS "guild_ids!"
               FROM command_replies r "# + $tail
            $(, $arg)*
        )
    };
}

/// A Command reply as an Admin writes it, whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CommandReplyInput {
    /// The name of a command of the list.
    command: String,
    /// 1 to 2000 characters. Trimmed.
    reply: String,
    all_guilds: bool,
    /// At least one when `all_guilds` is false; ignored when it is true.
    guild_ids: Vec<Uuid>,
}

struct Written {
    command: &'static str,
    reply: String,
    scope: Scope,
}

impl CommandReplyInput {
    fn checked(self) -> Result<Written, ApiError> {
        let (command, _) = reply_commands::COMMANDS
            .into_iter()
            .find(|(name, _)| *name == self.command)
            .ok_or_else(|| ApiError::Validation("command names no such command".into()))?;
        let reply = text::typed(&self.reply, MAX_REPLY_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("reply must be 1 to {MAX_REPLY_CHARS} characters"))
        })?;
        Ok(Written {
            command,
            reply,
            scope: Scope::typed(self.all_guilds, self.guild_ids)?,
        })
    }
}

/// List every Command reply.
///
/// Admin only. With the commands that take replies. A reply of a command the
/// bot does not know is left out.
#[utoipa::path(
    get,
    operation_id = "list_command_replies",
    path = "/discord/command-replies",
    tag = "discord",
    responses((status = 200, description = "The commands and their replies", body = CommandReplyList))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<CommandReplyList>, ApiError> {
    let commands: Vec<ReplyCommand> = reply_commands::COMMANDS
        .into_iter()
        .map(|(name, does)| ReplyCommand {
            name,
            fr: does.fr,
            en: does.en,
        })
        .collect();
    let names: Vec<String> = commands.iter().map(|c| c.name.to_owned()).collect();
    let replies = reply_query!("WHERE r.command = ANY($1) ORDER BY r.command, r.id", &names)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(CommandReplyList { commands, replies }))
}

/// Create a Command reply.
///
/// Admin only. The bot has it at once.
#[utoipa::path(
    post,
    operation_id = "create_command_reply",
    path = "/discord/command-replies",
    tag = "discord",
    request_body = CommandReplyInput,
    responses(
        (status = 201, description = "The new Command reply", body = CommandReply),
        (status = 422, description = "An unknown command, a text too short or too long, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<CommandReplyInput>,
) -> Result<(StatusCode, Json<CommandReply>), ApiError> {
    let new = input.checked()?;
    let id = CommandReplyId::new().get();
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "INSERT INTO command_replies (id, command, reply, all_guilds, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        id,
        new.command,
        new.reply,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    replace_links!(
        tx,
        "command_reply_guilds",
        "command_reply_id",
        id,
        &new.scope.guild_ids
    )
    .await?;
    let reply = reply_query!("WHERE r.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    changed(&state).await;
    Ok((StatusCode::CREATED, Json(reply)))
}

/// Replace a Command reply.
///
/// Admin only. Every field is taken from the body. The bot has it at once.
#[utoipa::path(
    put,
    operation_id = "replace_command_reply",
    path = "/discord/command-replies/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Command reply id")),
    request_body = CommandReplyInput,
    responses(
        (status = 200, description = "The Command reply as it is now", body = CommandReply),
        (status = 404, description = "No Command reply with this id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "An unknown command, a text too short or too long, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn replace(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<CommandReplyId>,
    Json(input): Json<CommandReplyInput>,
) -> Result<Json<CommandReply>, ApiError> {
    let new = input.checked()?;
    let id = id.get();
    let mut tx = state.db.begin().await?;
    // First: it holds the row, so two replacements cannot mix their Guilds.
    let done = sqlx::query!(
        "UPDATE command_replies SET command = $2, reply = $3, all_guilds = $4, updated_at = $5
         WHERE id = $1",
        id,
        new.command,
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
        "command_reply_guilds",
        "command_reply_id",
        id,
        &new.scope.guild_ids
    )
    .await?;
    let reply = reply_query!("WHERE r.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    changed(&state).await;
    Ok(Json(reply))
}

/// Delete a Command reply for good.
///
/// Admin only.
#[utoipa::path(
    delete,
    operation_id = "delete_command_reply",
    path = "/discord/command-replies/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Command reply id")),
    responses(
        (status = 204, description = "The Command reply is deleted"),
        (status = 404, description = "No Command reply with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<CommandReplyId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!("DELETE FROM command_replies WHERE id = $1", id.get())
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    changed(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
