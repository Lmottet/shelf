//! What the bot does with the gateway events.
//!
//! Taking an event never waits, so that the connection is always being read.
//! What it says about a Guild is stored behind, one event at a time and in the
//! order they came: a resume does not send an event again, so a database that
//! fails is tried until it takes it. Only what it rejects for its content is
//! given up, so that it cannot hold back what follows.

use std::{panic, time::Duration};

use tokio::{
    sync::mpsc,
    task::{JoinError, JoinSet},
};
use twilight_gateway::{Event, EventTypeFlags};
use twilight_model::{
    gateway::payload::incoming::GuildCreate,
    id::{Id, marker::GuildMarker},
};

use super::{commands, guilds, reactions};
use crate::{
    error::{Cause, log_failure},
    middleware::logging_panic,
    state::AppState,
};

/// The events the bot acts on; any other is ignored.
const WANTED: EventTypeFlags = EventTypeFlags::READY
    .union(EventTypeFlags::RESUMED)
    .union(EventTypeFlags::GUILD_CREATE)
    .union(EventTypeFlags::GUILD_UPDATE)
    .union(EventTypeFlags::GUILD_DELETE)
    .union(EventTypeFlags::INTERACTION_CREATE)
    .union(EventTypeFlags::MESSAGE_CREATE)
    .union(EventTypeFlags::MESSAGE_UPDATE);

/// The wait before storing is first tried again; it doubles up to the longest.
const FIRST_RETRY: Duration = Duration::from_millis(500);
const LONGEST_RETRY: Duration = Duration::from_secs(30);
/// How often a write may fail with the database there before it is given up.
const MOST_FAILURES: u32 = 5;

/// Why an event was not taken. Never carries the event: it holds names.
#[derive(Debug, thiserror::Error)]
pub enum EventError {
    #[error("the event could not be read")]
    Unreadable,
}

/// What one event leaves to store.
enum Write {
    /// The bot is in these Guilds and no other.
    Present(Vec<Id<GuildMarker>>),
    Joined(Id<GuildMarker>, String),
    Renamed(Id<GuildMarker>, String),
    Left(Id<GuildMarker>),
}

impl Write {
    async fn store(&self, state: &AppState) -> Result<(), sqlx::Error> {
        match self {
            Self::Present(present) => guilds::left_all_but(state, present).await,
            Self::Joined(guild, name) => guilds::joined(state, *guild, name).await,
            Self::Renamed(guild, name) => guilds::renamed(state, *guild, name).await,
            Self::Left(guild) => guilds::left(state, *guild).await,
        }
    }
}

/// Where gateway events go in, for the live connection and for tests alike.
/// Dropping it abandons what is not done yet: the next connection tells every
/// Guild again.
#[derive(Debug)]
pub struct Intake {
    state: AppState,
    writes: mpsc::UnboundedSender<Write>,
    storing: JoinSet<()>,
    /// What is being said to Discord.
    replies: JoinSet<()>,
    /// Said once, not at every event.
    told_not_stored: bool,
}

impl Intake {
    /// Must be called inside a Tokio runtime.
    pub fn new(state: AppState) -> Self {
        let (writes, queued) = mpsc::unbounded_channel();
        let mut storing = JoinSet::new();
        storing.spawn(store_in_order(state.clone(), queued));
        Self {
            state,
            writes,
            storing,
            replies: JoinSet::new(),
            told_not_stored: false,
        }
    }

    /// Act on one gateway event. `json` is the whole payload as Discord sends
    /// it. What needs the database or Discord is left to run behind.
    pub fn take(&mut self, json: String) -> Result<(), EventError> {
        reap(&mut self.replies);
        // twilight's errors quote the event, so they are dropped here.
        let Some(event) =
            twilight_gateway::parse(json, WANTED).map_err(|_| EventError::Unreadable)?
        else {
            return Ok(());
        };
        let state = self.state.clone();
        match Event::from(event) {
            // Lists every Guild the bot is in, unavailable ones included: the
            // others were removed while it was away.
            Event::Ready(ready) => {
                // Every Guild comes again, and is registered again.
                state.discord.forget_guild_registrations();
                state.discord.set_connected(true);
                state.discord.set_application(ready.application.id);
                self.spawn(
                    "register commands",
                    commands::register_global(state.clone()),
                );
                let present = ready.guilds.iter().map(|guild| guild.id).collect();
                self.store(Write::Present(present));
            }
            Event::Resumed => {
                state.discord.set_connected(true);
                self.spawn("register commands", commands::register_again(state.clone()));
            }
            Event::GuildCreate(created) => {
                // An unavailable Guild comes without a name.
                if let GuildCreate::Available(guild) = *created {
                    self.store(Write::Joined(guild.id, guild.name));
                }
            }
            Event::GuildUpdate(guild) => {
                self.store(Write::Renamed(guild.id, guild.name.clone()));
            }
            // `unavailable` is an outage: the bot is still in the Guild.
            Event::GuildDelete(guild) if guild.unavailable != Some(true) => {
                // There is no list left to register there.
                state.discord.record_registration(Some(guild.id), true);
                self.store(Write::Left(guild.id));
            }
            // Not behind the writes: Discord waits 3 seconds for an answer.
            Event::InteractionCreate(created) => {
                self.spawn("command", commands::dispatch(state.clone(), created.0));
            }
            // Not behind the writes: a reply does not wait for them.
            Event::MessageUpdate(updated) => {
                self.spawn("edit reaction", reactions::edited(state.clone(), updated.0));
            }
            Event::MessageCreate(created) => {
                self.spawn("reaction", reactions::react(state.clone(), created.message));
            }
            _ => {}
        }
        Ok(())
    }

    fn spawn(&mut self, task: &'static str, work: impl Future<Output = ()> + Send + 'static) {
        self.replies.spawn(logging_panic(task, work));
    }

    /// Wait until everything taken is stored and answered.
    pub async fn finish(self) {
        for error in self.settle().await {
            failed(&error);
        }
    }

    /// Wait for every task and return those that failed.
    async fn settle(self) -> Vec<JoinError> {
        let Self {
            writes,
            mut storing,
            mut replies,
            ..
        } = self;
        drop(writes);
        let mut errors = join_all(&mut storing).await;
        errors.extend(join_all(&mut replies).await);
        errors
    }

    fn store(&mut self, write: Write) {
        // Refused only if the storing task has failed.
        if self.writes.send(write).is_err() && !self.told_not_stored {
            self.told_not_stored = true;
            tracing::error!("Discord events are no longer stored");
        }
    }
}

/// Take one event and wait for all it leads to. Unlike the live connection,
/// it passes on a panic, so that a test sees it.
pub async fn handle_event(state: &AppState, json: String) -> Result<(), EventError> {
    let mut intake = Intake::new(state.clone());
    intake.take(json)?;
    for error in intake.settle().await {
        if error.is_panic() {
            panic::resume_unwind(error.into_panic());
        }
    }
    Ok(())
}

async fn store_in_order(state: AppState, mut queued: mpsc::UnboundedReceiver<Write>) {
    let mut registrations = JoinSet::new();
    logging_panic("store Discord events", async {
        while let Some(write) = queued.recv().await {
            let mut wait = FIRST_RETRY;
            let mut failures = 0;
            // A bug that keeps a write failing is reported once, not at every try.
            let mut reported = false;
            while let Err(error) = write.store(&state).await {
                // A database that is away is waited for; anything else holds the
                // later writes back only so long.
                let away = is_away(&error);
                failures += u32::from(!away);
                if is_rejected(&error) || failures >= MOST_FAILURES {
                    // The message names no value, so no name is logged.
                    tracing::error!(
                        error_kind = %error.kind(),
                        %error,
                        "Discord event not stored, given up"
                    );
                    break;
                }
                // What is not the database being away is reported if given up.
                if away && !reported {
                    log_failure!(&error, ?wait, "Discord event not stored, trying again");
                    reported = !error.expected();
                } else {
                    tracing::warn!(%error, ?wait, "Discord event not stored, trying again");
                }
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(LONGEST_RETRY);
            }
            reap(&mut registrations);
            // Each connection brings every Guild again. Its list depends on its
            // settings, so it is registered once it is stored.
            if let Write::Joined(guild, _) = write {
                let register = commands::register_guild(state.clone(), guild);
                registrations.spawn(logging_panic("register commands", register));
            }
        }
    })
    .await;
    for error in join_all(&mut registrations).await {
        // Ends this task with it: `settle` reports it.
        if error.is_panic() {
            panic::resume_unwind(error.into_panic());
        }
    }
}

/// Whether the database could not be reached, or asks to be tried again: the
/// connection, a restart, a lack of resources or a transaction to run again.
fn is_away(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::Protocol(_)
        | sqlx::Error::PoolTimedOut
        | sqlx::Error::PoolClosed
        | sqlx::Error::WorkerCrashed => true,
        error => error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code)
            .is_some_and(|code| {
                ["08", "40", "53", "57"]
                    .iter()
                    .any(|class| code.starts_with(class))
            }),
    }
}

/// Whether the database refuses the data itself (SQLSTATE class 22, data, or
/// 23, integrity): trying again cannot help.
fn is_rejected(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| code.starts_with("22") || code.starts_with("23"))
}

/// Clear away the tasks that have ended.
fn reap(tasks: &mut JoinSet<()>) {
    while let Some(done) = tasks.try_join_next() {
        if let Err(error) = done {
            failed(&error);
        }
    }
}

/// A panic is already logged, by the task itself.
fn failed(error: &JoinError) {
    if !error.is_panic() {
        tracing::error!(%error, error_kind = "cancelled", "a Discord task failed");
    }
}

/// Wait for every task and return those that failed.
async fn join_all(tasks: &mut JoinSet<()>) -> Vec<JoinError> {
    let mut errors = Vec::new();
    while let Some(done) = tasks.join_next().await {
        errors.extend(done.err());
    }
    errors
}
