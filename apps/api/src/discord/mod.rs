//! The Discord bot (ADR 0006): a task of the API process. `gateway` holds the
//! connection, `handle` is what the rest of the API sees, `events` does what one gateway event asks for, `guilds` keeps
//! the Guilds and serves them to Admins, `commands` owns the slash command menu
//! and answers a command, `health` tells a monitor when the
//! connection is lost.

pub(crate) mod channels;
pub(crate) mod commands;
mod events;
mod gateway;
pub(crate) mod guilds;
mod handle;
pub(crate) mod health;
mod settings;

pub use commands::{Audience, Descriptions, Menu, Run, SlashCommand};
pub use events::{EventError, handle_event};
pub use gateway::{Bot, start};
pub use handle::Discord;
pub use settings::{GuildSettings, guild_settings};
