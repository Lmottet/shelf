//! `/shh`: the bot stops doing things on its own in a Guild for 8 hours, until
//! an Admin ends it. Commands still answer.

use axum::{extract::State, http::StatusCode};
use futures_util::future::BoxFuture;
use time::Duration;
use twilight_interactions::command::CreateCommand;
use uuid::Uuid;

use super::{Audience, Descriptions, Invocation, Menu, SlashCommand, guilds, guilds::DiscordId};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::Path,
    ids::GuildId,
    state::AppState,
};

const SILENCE: Duration = Duration::hours(8);

#[derive(CreateCommand)]
#[command(name = "shh", desc = "replaced by the list")]
struct Shh;

pub(super) fn all() -> Vec<SlashCommand> {
    let does = Descriptions {
        fr: "Fait taire les réactions pendant 8 heures",
        en: "Silences reactions for 8 hours",
    };
    vec![SlashCommand::new::<Shh>(
        Audience::Anyone,
        Menu::AnyFun,
        does,
        shh,
    )]
}

/// Start the 8 hours, again if they are running.
fn shh(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let french = used.locale.as_deref() == Some("fr");
        let silenced = match used.guild {
            Some(guild) => {
                let now = used.state.clock.now();
                sqlx::query!(
                    "UPDATE guilds SET silenced_until = $2, updated_at = $3 WHERE discord_id = $1",
                    DiscordId::from(guild) as DiscordId,
                    now + SILENCE,
                    now,
                )
                .execute(&used.state.db)
                .await
                .map(|done| done.rows_affected() > 0)
            }
            None => Ok(false),
        };
        let reply = match silenced {
            Ok(true) => {
                guilds::apply(&used.state, None).await;
                if french {
                    "Je me tais pendant 8 heures."
                } else {
                    "I’ll keep quiet for 8 hours."
                }
            }
            failed => {
                if let Err(error) = failed {
                    tracing::warn!(%error, "Discord silence not saved");
                }
                if french {
                    "La commande n’a pas marché. Réessaie."
                } else {
                    "The command didn’t work. Try again."
                }
            }
        };
        reply.to_owned()
    })
}

/// End a Guild's `/shh`.
///
/// Admin only. A Guild that is not silent is left as it is.
#[utoipa::path(
    delete,
    operation_id = "end_silence",
    path = "/discord/guilds/{id}/silence",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Guild id")),
    responses(
        (status = 204, description = "The Guild is not silent"),
        (status = 404, description = "No Guild with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn end(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<GuildId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "UPDATE guilds SET silenced_until = NULL, updated_at = $2 WHERE id = $1",
        id.get(),
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    guilds::apply(&state, None).await;
    Ok(StatusCode::NO_CONTENT)
}
