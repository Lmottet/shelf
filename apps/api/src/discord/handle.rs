//! What the rest of the API shares with the bot, in `AppState`: the HTTP
//! client and whether the gateway connection is up.

use std::{
    fmt,
    sync::{Mutex, MutexGuard, PoisonError},
};

use secrecy::ExposeSecret;
use time::{Duration, OffsetDateTime};
use twilight_http::Client;

use super::settings;
use crate::{clock::Clock, config::Config};

pub struct Discord {
    http: Option<Client>,
    pub(super) settings: settings::Cache,
    clock: Clock,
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
                .build()
        });
        Self {
            http,
            settings: settings::Cache::default(),
            down_since: Mutex::new(Some(clock.now())),
            clock,
        }
    }

    /// Discord's HTTP API as the bot; `None` when no token is set.
    pub fn http(&self) -> Option<&Client> {
        self.http.as_ref()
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
