//! What Admins write for the bot: one module per kind (its Admin API and SQL),
//! `scope` for the Guilds an entry shows in, `write` for how an Admin's change reaches the
//! bot, `cache` for what it reads and, here, how a reply is chosen. `*_commands` are the slash commands that post it.

pub(crate) mod birthdays;
mod cache;
pub(crate) mod command_replies;
pub(crate) mod random_replies;
pub(super) mod reply_commands;
pub(crate) mod scope;
pub(super) mod song_commands;
pub(crate) mod songs;
pub(crate) mod triggers;
mod write;

use crate::{discord::posts::MESSAGE_CHARS, error::ApiError, text};

pub(super) use cache::Cache;
pub(crate) use cache::{Content, changed, content};
pub(crate) use write::ContentWrite;

/// What the bot posts when it has nothing to say.
pub(crate) const CONFUSED_GIF: &str = "https://media2.giphy.com/media/v1.Y2lkPTZjMDliOTUyZDRwN2V5aTgxYTB1bnNtMXAycXM1MjI2MDRreW8zeGNlZGZiOWwwbCZlcD12MV9pbnRlcm5hbF9naWZfYnlfaWQmY3Q9Zw/xT0xeuOy2Fcl9vDGiA/giphy.gif";

/// A text the bot posts, as typed in `field`.
fn message(field: &str, raw: &str) -> Result<String, ApiError> {
    text::typed(raw, MESSAGE_CHARS).ok_or_else(|| {
        ApiError::Validation(format!("{field} must be 1 to {MESSAGE_CHARS} characters"))
    })
}

/// An entry's name: one line, since a list gives each its own.
fn name_line(raw: &str, max: usize) -> Result<String, ApiError> {
    text::typed(raw, max)
        .filter(|name| !name.chars().any(char::is_control))
        .ok_or_else(|| {
            ApiError::Validation(format!("name must be 1 to {max} characters on one line"))
        })
}

/// One of `choices`, each as likely as the next; `None` when there is none.
pub(crate) fn any_of<T>(choices: &[T]) -> Option<&T> {
    // Without randomness from the system, the first one.
    let random = getrandom::u64().unwrap_or_default();
    let index = random.checked_rem(choices.len() as u64)?;
    choices.get(usize::try_from(index).ok()?)
}
