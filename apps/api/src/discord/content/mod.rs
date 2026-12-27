//! What Admins write for the bot: one module per kind (its Admin API and SQL),
//! `scope` for the Guilds an entry shows in, and `cache` for what the bot reads.

mod cache;
pub(crate) mod scope;
pub(crate) mod songs;

pub(super) use cache::Cache;
pub(crate) use cache::{Content, changed, content};

/// What the bot posts when it has nothing to say.
pub(crate) const CONFUSED_GIF: &str = "https://media2.giphy.com/media/v1.Y2lkPTZjMDliOTUyZDRwN2V5aTgxYTB1bnNtMXAycXM1MjI2MDRreW8zeGNlZGZiOWwwbCZlcD12MV9pbnRlcm5hbF9naWZfYnlfaWQmY3Q9Zw/xT0xeuOy2Fcl9vDGiA/giphy.gif";
