//! What the bot does with one gateway event.

use futures_util::future::BoxFuture;
use twilight_gateway::{Event, EventTypeFlags};
use twilight_model::gateway::payload::incoming::GuildCreate;

use super::{commands, guilds};
use crate::state::AppState;

/// The events the bot acts on; any other is ignored.
const WANTED: EventTypeFlags = EventTypeFlags::READY
    .union(EventTypeFlags::RESUMED)
    .union(EventTypeFlags::GUILD_CREATE)
    .union(EventTypeFlags::GUILD_UPDATE)
    .union(EventTypeFlags::GUILD_DELETE)
    .union(EventTypeFlags::INTERACTION_CREATE);

/// Why an event was not handled. Never carries the event: it holds names.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("the event could not be read")]
    Unreadable,
    #[error("the event could not be stored: {0}")]
    Database(#[from] sqlx::Error),
}

/// What an event leaves to say to Discord. The live connection runs it on the
/// side: a slow Discord must not stop the gateway from being read.
pub(super) type Reply = Option<BoxFuture<'static, ()>>;

/// Do everything one gateway event asks for. `json` is the whole payload as
/// Discord sends it, for the live connection and for tests alike.
pub async fn handle_event(state: &AppState, json: String) -> Result<(), EventError> {
    if let Some(reply) = take_in(state, json).await? {
        reply.await;
    }
    Ok(())
}

/// Store what an event says, in the order events come, and return the rest.
pub(super) async fn take_in(state: &AppState, json: String) -> Result<Reply, EventError> {
    // twilight's errors quote the event, so they are dropped here.
    let Some(event) = twilight_gateway::parse(json, WANTED).map_err(|_| EventError::Unreadable)?
    else {
        return Ok(None);
    };
    let mut reply: Reply = None;
    match Event::from(event) {
        // Lists every Guild the bot is in, unavailable ones included: the
        // others were removed while it was away.
        Event::Ready(ready) => {
            state.discord.set_connected(true);
            state.discord.set_application(ready.application.id);
            let present: Vec<_> = ready.guilds.iter().map(|guild| guild.id).collect();
            guilds::left_all_but(state, &present).await?;
            reply = Some(Box::pin(commands::register_global(state.clone())));
        }
        Event::Resumed => state.discord.set_connected(true),
        Event::GuildCreate(created) => {
            // An unavailable Guild comes without a name.
            if let GuildCreate::Available(guild) = *created {
                guilds::joined(state, guild.id, &guild.name).await?;
                // Each connection brings every Guild again.
                reply = Some(Box::pin(commands::register_guild(state.clone(), guild.id)));
            }
        }
        Event::GuildUpdate(guild) => guilds::renamed(state, guild.id, &guild.name).await?,
        // `unavailable` is an outage: the bot is still in the Guild.
        Event::GuildDelete(guild) if guild.unavailable != Some(true) => {
            guilds::left(state, guild.id).await?;
        }
        Event::InteractionCreate(created) => {
            reply = Some(Box::pin(commands::dispatch(state.clone(), created.0)));
        }
        _ => {}
    }
    Ok(reply)
}
