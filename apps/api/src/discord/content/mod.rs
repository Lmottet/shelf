//! What Admins write for the bot: one module per kind (its Admin API and SQL),
//! `scope` for the Guilds an entry shows in, `cache` for what the bot reads and,
//! here, how a reply is chosen. `*_commands` are the slash commands that post it.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(crate) mod birthdays;
mod cache;
pub(crate) mod command_replies;
pub(crate) mod random_replies;
pub(super) mod reply_commands;
pub(crate) mod scope;
pub(super) mod song_commands;
pub(crate) mod songs;
pub(crate) mod triggers;

pub(super) use cache::Cache;
pub(crate) use cache::{Content, changed, content};

/// What the bot posts when it has nothing to say.
pub(crate) const CONFUSED_GIF: &str = "https://media2.giphy.com/media/v1.Y2lkPTZjMDliOTUyZDRwN2V5aTgxYTB1bnNtMXAycXM1MjI2MDRreW8zeGNlZGZiOWwwbCZlcD12MV9pbnRlcm5hbF9naWZfYnlfaWQmY3Q9Zw/xT0xeuOy2Fcl9vDGiA/giphy.gif";

/// One of `choices`, each as likely as the next; `None` when there is none.
pub(crate) fn any_of<T>(choices: &[T]) -> Option<&T> {
    // Without randomness from the system, the first one.
    let random = getrandom::u64().unwrap_or_default();
    let index = random.checked_rem(choices.len() as u64)?;
    choices.get(usize::try_from(index).ok()?)
}

/// Lower case and without accents, for matching what someone typed.
pub(crate) fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}
