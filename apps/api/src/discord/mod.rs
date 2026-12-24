//! The Discord bot (ADR 0006): a task of the API process. `gateway` holds the
//! connection, `handle` is what the rest of the API sees, `events` does what one gateway event asks for, `guilds` keeps
//! the Guilds and serves them to Admins.

pub(crate) mod channels;
mod events;
mod gateway;
pub(crate) mod guilds;
mod handle;
mod settings;

pub use events::{EventError, handle_event};
pub use gateway::{Bot, start};
pub use handle::Discord;
pub use settings::{GuildSettings, guild_settings};
