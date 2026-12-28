//! All content held in memory (`reload`). Read again after each Admin change,
//! and once it is old. A load that fails keeps what was held, even after a
//! change: an old Song is better than none.
//!
//! A kind is one field of [`Content`] and one line of [`load`].

use std::sync::Arc;

use tracing::Instrument;

use super::{birthdays, command_replies, random_replies, songs, triggers};
use crate::{
    discord::reload::Reloading, error::log_failure, middleware::logging_panic, state::AppState,
};

#[derive(Debug, Default)]
pub(crate) struct Content {
    pub songs: Vec<songs::Cached>,
    pub triggers: Vec<triggers::Cached>,
    pub command_replies: Vec<command_replies::Cached>,
    pub birthdays: Vec<birthdays::Cached>,
    pub random_replies: Vec<random_replies::Cached>,
}

#[derive(Debug, Default)]
pub(in crate::discord) struct Cache(Reloading<Content>);

/// The content as last read, reading it first when it is due. An error only
/// when nothing was ever read.
pub(crate) async fn content(state: &AppState) -> Result<Arc<Content>, sqlx::Error> {
    let compare = |held: &Content, fresh: &Content| {
        // Another process, or a script, changed what is due.
        if held.birthdays != fresh.birthdays {
            state.timer_wake.notify_one();
        }
    };
    let cache = &state.discord.content.0;
    cache.get(&state.clock, || load(state), compare).await
}

/// Bring the bot in line with a change that is committed. In a task of its own,
/// so that a request that is dropped cannot leave the bot on the old content.
/// Never fails the request: a load that fails is tried again by the next reader.
pub(crate) async fn changed(state: &AppState) {
    let wait = state.config.provider_timeout;
    let state = state.clone();
    let reloading = async move {
        state.discord.content.0.stale().await;
        if let Err(error) = content(&state).await {
            log_failure!(&error, "Discord content not reloaded");
        }
        // A change of content can change what is due.
        state.timer_wake.notify_one();
    };
    // What the task logs is still a line of the request that made the change.
    let reloading = logging_panic("reload Discord content", reloading).in_current_span();
    let reloading = tokio::spawn(reloading);
    let _ = tokio::time::timeout(wait, reloading).await;
}

/// One query at a time, so that no connection is held while another is taken.
async fn load(state: &AppState) -> Result<Content, sqlx::Error> {
    Ok(Content {
        songs: songs::cached(&state.db).await?,
        triggers: triggers::cached(&state.db).await?,
        command_replies: command_replies::cached(&state.db).await?,
        birthdays: birthdays::cached(&state.db).await?,
        random_replies: random_replies::cached(&state.db).await?,
    })
}
