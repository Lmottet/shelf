//! The Discord bot (ADR 0006): a task of the API process. `gateway` holds the
//! connection, `handle` is what the rest of the API sees, `events` takes the gateway events in, `guilds` keeps
//! the Guilds and serves them to Admins, `content` what Admins write for the bot, `reactions` what it does on its own after a message, `commands` owns the slash command menu
//! and answers a command, `timed_posts`
//! posts what is due on its own, through `posts`, `silence` is `/shh` and its end, `health` tells a monitor when the
//! connection is lost.

pub(crate) mod channels;
pub(crate) mod commands;
pub(crate) mod content;
mod events;
mod gateway;
pub(crate) mod guilds;
mod handle;
pub(crate) mod health;
pub(crate) mod posts;
mod reactions;
mod settings;
pub(crate) mod silence;
pub(crate) mod timed_posts;

pub use commands::{Audience, Complete, Descriptions, Invocation, Menu, Run, SlashCommand};
pub use events::{EventError, Intake, handle_event};
pub use gateway::{Bot, start};
pub use handle::Discord;
pub(crate) use settings::reload_settings;
pub use settings::{GuildSettings, guild_settings};
