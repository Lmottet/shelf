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

    /// Send every batch, a failed one not stopping the next. Whether Expo may
    /// have accepted any message.
    pub(super) async fn send(&self, messages: &[Envelope<'_>]) -> bool {
        let mut accepted = false;
        for batch in messages.chunks(BATCH) {
            accepted |= self.send_batch(batch).await;
        }
        accepted
    }

    async fn send_batch(&self, batch: &[Envelope<'_>]) -> bool {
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
                Ok(res) if res.status().is_success() => return accepted(res).await,
                Ok(res) => {
                    let status = res.status();
                    tracing::warn!(status = status.as_u16(), "Expo refused a send");
                    if status != StatusCode::TOO_MANY_REQUESTS && !status.is_server_error() {
                        return false;
                    }
                }
                Err(error) => {
                    tracing::warn!(error = %error.without_url(), "Expo send failed");
                }
            }
            let Some(wait) = waits.next() else {
                return false;
            };
            tokio::time::sleep(*wait).await;
        }
    }
}

/// Whether the tickets of a successful answer hold an accepted message. An
/// answer that cannot be read counts as one: sending again could double it.
async fn accepted(res: reqwest::Response) -> bool {
    match res.json::<Answer>().await {
        Ok(answer) => {
            let refused = answer.data.iter().filter(|t| t.status != "ok").count();
            if refused > 0 {
                tracing::warn!(refused, "Expo refused some messages");
            }
            refused < answer.data.len()
        }
        Err(error) => {
            tracing::warn!(error = %error.without_url(), "Expo answer unreadable");
            true
        }
    }
}
