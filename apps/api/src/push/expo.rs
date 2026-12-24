//! The [Expo Push Service](https://docs.expo.dev/push-notifications/sending-notifications/):
//! one request per 100 messages, retried on what may pass. Request and ticket
//! shapes as its documentation gave them on 2026-12-21.

use std::time::Duration;

use reqwest::{StatusCode, redirect};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use url::Url;

/// The most messages Expo takes in one request.
const BATCH: usize = 100;
const TIMEOUT: Duration = Duration::from_secs(10);
/// The waits before the second and the third attempt.
const BACKOFF: [Duration; 2] = [Duration::from_millis(250), Duration::from_millis(750)];

/// One phone's message. No `Debug`: `to` is its token.
#[derive(Serialize)]
pub(super) struct Envelope<'a> {
    pub(super) to: &'a str,
    pub(super) title: &'a str,
    pub(super) body: &'a str,
    #[serde(rename = "channelId")]
    pub(super) channel_id: &'a str,
    pub(super) priority: &'static str,
    pub(super) data: &'a serde_json::Value,
}

/// How one message ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Accepted,
    /// Expo did not take it: sending it again cannot double it.
    Refused,
    /// Expo may have taken it: sending it again could double it.
    Unknown,
}

/// What Expo says of one message, in the order the messages were sent.
#[derive(Deserialize)]
struct Ticket {
    status: String,
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Ticket>,
}

pub(crate) struct Expo {
    http: reqwest::Client,
    send_url: Url,
    access_token: SecretString,
}

/// Written by hand: never the access token.
impl std::fmt::Debug for Expo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Expo")
            .field("send_url", &self.send_url.as_str())
            .finish_non_exhaustive()
    }
}

impl Expo {
    /// `base` ends with a slash, as `config` reads it.
    pub(crate) fn new(base: &Url, access_token: SecretString) -> Self {
        #[allow(clippy::expect_used, reason = "a literal relative path always joins")]
        let send_url = base.join("--/api/v2/push/send").expect("static path");
        #[allow(
            clippy::expect_used,
            reason = "the builder fails only if TLS cannot start"
        )]
        let http = reqwest::Client::builder()
            .redirect(redirect::Policy::none())
            .timeout(TIMEOUT)
            .build()
            .expect("static reqwest client configuration");
        Self {
            http,
            send_url,
            access_token,
        }
    }

    /// Send every batch, a failed one not stopping the next. One outcome per
    /// message, in the order given.
    pub(super) async fn send(&self, messages: &[Envelope<'_>]) -> Vec<Outcome> {
        let mut outcomes = Vec::with_capacity(messages.len());
        for batch in messages.chunks(BATCH) {
            outcomes.extend(self.send_batch(batch).await);
        }
        outcomes
    }

    async fn send_batch(&self, batch: &[Envelope<'_>]) -> Vec<Outcome> {
        let refused = || vec![Outcome::Refused; batch.len()];
        let mut waits = BACKOFF.iter();
        loop {
            let answer = self
                .http
                .post(self.send_url.clone())
                .bearer_auth(self.access_token.expose_secret())
                .json(batch)
                .send()
                .await;
            match answer {
                Ok(res) if res.status().is_success() => return outcomes(res, batch.len()).await,
                Ok(res) => {
                    let status = res.status();
                    tracing::warn!(status = status.as_u16(), "Expo refused a send");
                    if status != StatusCode::TOO_MANY_REQUESTS && !status.is_server_error() {
                        return refused();
                    }
                }
                Err(error) => {
                    tracing::warn!(error = %error.without_url(), "Expo send failed");
                }
            }
            let Some(wait) = waits.next() else {
                return refused();
            };
            tokio::time::sleep(*wait).await;
        }
    }
}

/// The tickets of a successful answer, one per message of the batch. An answer
/// that cannot be read, or does not have one each, leaves every message
/// unknown.
async fn outcomes(res: reqwest::Response, sent: usize) -> Vec<Outcome> {
    let tickets = match res.json::<Answer>().await {
        Ok(answer) if answer.data.len() == sent => answer.data,
        Ok(_) => {
            tracing::warn!("Expo answered with the wrong number of tickets");
            return vec![Outcome::Unknown; sent];
        }
        Err(error) => {
            tracing::warn!(error = %error.without_url(), "Expo answer unreadable");
            return vec![Outcome::Unknown; sent];
        }
    };
    let outcomes: Vec<_> = tickets
        .iter()
        .map(|ticket| {
            if ticket.status == "ok" {
                Outcome::Accepted
            } else {
                Outcome::Refused
            }
        })
        .collect();
    let refused = outcomes.iter().filter(|o| **o == Outcome::Refused).count();
    if refused > 0 {
        tracing::warn!(refused, "Expo refused some messages");
    }
    outcomes
}
