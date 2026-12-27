//! What the rest of the API shares with the bot, in `AppState`: the HTTP
//! client, which application it speaks for and whether the gateway connection is up.

use std::{
    collections::HashSet,
    fmt,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
};

use secrecy::ExposeSecret;
use time::{Duration, OffsetDateTime};
use twilight_http::Client;
use twilight_model::{
    channel::message::AllowedMentions,
    id::{
        Id,
        marker::{ApplicationMarker, GuildMarker},
    },
};

use super::{content, library_commands, settings};
use crate::{clock::Clock, config::Config, ratelimit::WindowLimiter};

pub struct Discord {
    http: Option<Client>,
    pub(super) settings: settings::Cache,
    /// One per User over all the Library commands.
    pub(super) library_limiter: WindowLimiter,
    /// Who the Library commands suggest.
    pub(super) members: library_commands::Members,
    pub(super) content: content::Cache,
    clock: Clock,
    /// Told by Discord when the bot first connects.
    application_id: OnceLock<Id<ApplicationMarker>>,
    /// Held while a command list is replaced.
    pub(super) registering: tokio::sync::Mutex<()>,
    /// The command lists Discord did not take: a Guild's, or `None` for the
    /// global one.
    unregistered: Mutex<HashSet<Option<Id<GuildMarker>>>>,
    /// `None` while connected.
    down_since: Mutex<Option<OffsetDateTime>>,
}

/// The client holds the token.
impl fmt::Debug for Discord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Discord").finish_non_exhaustive()
    }
}

impl Discord {
    /// With a token, must be called inside a Tokio runtime: the client's rate
    /// limiter is a task.
    pub(crate) fn new(config: &Config, clock: Clock) -> Self {
        let http = config.discord_bot_token.as_ref().map(|token| {
            let url = &config.discord_api_base_url;
            // twilight takes the host and path without a scheme.
            let host = url.host_str().unwrap_or_default();
            let port = url.port().map_or_default(|p| format!(":{p}"));
            let prefix = url.path().trim_end_matches('/');
            Client::builder()
                .token(token.expose_secret().to_owned())
                .proxy(format!("{host}{port}{prefix}"), url.scheme() == "http")
                // Nothing the bot posts may notify anyone.
                .default_allowed_mentions(AllowedMentions::default())
                .build()
        });
        Self {
            http,
            settings: settings::Cache::default(),
            library_limiter: WindowLimiter::library_commands_default(),
            members: library_commands::Members::default(),
            content: content::Cache::default(),
            application_id: OnceLock::new(),
            registering: tokio::sync::Mutex::default(),
            unregistered: Mutex::default(),
            down_since: Mutex::new(Some(clock.now())),
            clock,
        }
    }

    /// Discord's HTTP API as the bot; `None` when no token is set.
    pub fn http(&self) -> Option<&Client> {
        self.http.as_ref()
    }

    /// The client and the application whose commands it registers; `None`
    /// without a token or before the first connection.
    pub(super) fn application(&self) -> Option<(&Client, Id<ApplicationMarker>)> {
        Some((self.http()?, *self.application_id.get()?))
    }

    pub(super) fn set_application(&self, id: Id<ApplicationMarker>) {
        // The token names one application: it never changes.
        let _ = self.application_id.set(id);
    }

    pub(super) fn record_registration(&self, list: Option<Id<GuildMarker>>, taken: bool) {
        let mut unregistered = self.unregistered_lists();
        if taken {
            unregistered.remove(&list);
        } else {
            unregistered.insert(list);
        }
    }

    pub(super) fn forget_guild_registrations(&self) {
        self.unregistered_lists().retain(Option::is_none);
    }

    pub(super) fn unregistered(&self) -> Vec<Option<Id<GuildMarker>>> {
        self.unregistered_lists().iter().copied().collect()
    }

    fn unregistered_lists(&self) -> MutexGuard<'_, HashSet<Option<Id<GuildMarker>>>> {
        // Each change is one insert or remove.
        self.unregistered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether there is a bot, and it has been disconnected for longer than
    /// `tolerated`. Without a token the connection counts as down since startup.
    pub(super) fn is_lost(&self, tolerated: Duration) -> bool {
        self.http.is_some() && self.down_for().is_some_and(|down| down > tolerated)
    }

    /// How long the gateway connection has been down, counted from startup
    /// when it never came up; `None` while it is up.
    pub fn down_for(&self) -> Option<Duration> {
        self.down_since().map(|since| self.clock.now() - since)
    }

    /// Record that the gateway connection is up or down. Called again while
    /// down, it keeps the time the connection was first lost.
    pub fn set_connected(&self, connected: bool) {
        let mut down_since = self.down_since();
        if connected {
            *down_since = None;
        } else {
            down_since.get_or_insert_with(|| self.clock.now());
        }
    }

    fn down_since(&self) -> MutexGuard<'_, Option<OffsetDateTime>> {
        // A timestamp cannot be left half written.
        self.down_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
