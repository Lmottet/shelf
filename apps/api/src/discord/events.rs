//! What the bot does with one gateway event.

use twilight_gateway::{Event, EventTypeFlags};
use twilight_model::gateway::payload::incoming::GuildCreate;

use super::guilds;
use crate::state::AppState;

/// The events the bot acts on; any other is ignored.
const WANTED: EventTypeFlags = EventTypeFlags::READY
    .union(EventTypeFlags::RESUMED)
    .union(EventTypeFlags::GUILD_CREATE)
    .union(EventTypeFlags::GUILD_UPDATE)
    .union(EventTypeFlags::GUILD_DELETE);

/// Why an event was not handled. Never carries the event: it holds names.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("the event could not be read")]
    Unreadable,
    #[error("the event could not be stored: {0}")]
    Database(#[from] sqlx::Error),
}

/// Do everything one gateway event asks for. `json` is the whole payload as
/// Discord sends it, for the live connection and for tests alike.
pub async fn handle_event(state: &AppState, json: String) -> Result<(), EventError> {
    // twilight's errors quote the event, so they are dropped here.
    let Some(event) = twilight_gateway::parse(json, WANTED).map_err(|_| EventError::Unreadable)?
    else {
        return Ok(());
    };
    match Event::from(event) {
        // Lists every Guild the bot is in, unavailable ones included: the
        // others were removed while it was away.
        Event::Ready(ready) => {
            state.discord.set_connected(true);
            let present: Vec<_> = ready.guilds.iter().map(|guild| guild.id).collect();
            guilds::left_all_but(state, &present).await?;
        }
        Event::Resumed => state.discord.set_connected(true),
        Event::GuildCreate(created) => {
            // An unavailable Guild comes without a name.
            if let GuildCreate::Available(guild) = *created {
                guilds::joined(state, guild.id, &guild.name).await?;
            }
        }
        Event::GuildUpdate(guild) => guilds::renamed(state, guild.id, &guild.name).await?,
        // `unavailable` is an outage: the bot is still in the Guild.
        Event::GuildDelete(guild) if guild.unavailable != Some(true) => {
            guilds::left(state, guild.id).await?;
        }
        _ => {}
    }
    Ok(())
}
