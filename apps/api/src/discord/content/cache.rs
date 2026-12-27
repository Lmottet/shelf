//! All content held in memory, so that a message or a command costs no query.
//! Read again after each Admin change, and once it is 5 minutes old; nothing
//! reloads it while nothing asks. A load that fails keeps what was held.
//!
//! A kind is one field of [`Content`] and one line of [`load`].

use crate::error::log_failure;
use crate::middleware::logging_panic;
use std::sync::Arc;
use tracing::Instrument;

use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;

use super::{birthdays, command_replies, random_replies, songs, triggers};
use crate::state::AppState;

const RELOAD_AFTER: Duration = Duration::minutes(5);

#[derive(Debug, Default)]
pub(crate) struct Content {
    pub songs: Vec<songs::Cached>,
    pub triggers: Vec<triggers::Cached>,
    pub command_replies: Vec<command_replies::Cached>,
    pub birthdays: Vec<birthdays::Cached>,
    pub random_replies: Vec<random_replies::Cached>,
}

#[derive(Debug, Default)]
struct Held {
    /// `None` until something was read.
    content: Option<Arc<Content>>,
    /// `None` when it must be read again.
    loaded_at: Option<OffsetDateTime>,
}

/// Locked while loading, so that a load started before a change cannot store
/// what it read after the change was announced.
#[derive(Debug, Default)]
pub(in crate::discord) struct Cache(Mutex<Held>);

/// The content as last read, reading it first when it is due. An error only
/// when nothing was ever read.
pub(crate) async fn content(state: &AppState) -> Result<Arc<Content>, sqlx::Error> {
    let mut held = state.discord.content.0.lock().await;
    let now = state.clock.now();
    if let Some(content) = &held.content
        && held.loaded_at.is_some_and(|at| now - at < RELOAD_AFTER)
    {
        return Ok(content.clone());
    }
    match load(state).await {
        Ok(content) => {
            // Another process, or a script, changed what is due.
            if (held.content.as_ref()).is_some_and(|held| held.birthdays != content.birthdays) {
                state.timer_wake.notify_one();
            }
            let content = Arc::new(content);
            *held = Held {
                content: Some(content.clone()),
                loaded_at: Some(now),
            };
            Ok(content)
        }
        // Better what was there than nothing; the next caller tries again.
        Err(error) => match &held.content {
            Some(content) => {
                log_failure!(&error, "Discord content not reloaded");
                Ok(content.clone())
            }
            None => Err(error),
        },
    }
}

/// What is held no longer matches the database.
async fn stale(state: &AppState) {
    state.discord.content.0.lock().await.loaded_at = None;
}

/// Bring the bot in line with a change that is committed. In a task of its own,
/// so that a request that is dropped cannot leave the bot on the old content.
/// Never fails the request: a load that fails is tried again by the next reader.
pub(crate) async fn changed(state: &AppState) {
    let wait = state.config.provider_timeout;
    let state = state.clone();
    let reloading = async move {
        stale(&state).await;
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
