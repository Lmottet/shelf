//! The [Expo Push Service](https://docs.expo.dev/push-notifications/sending-notifications/):
//! one send request per 100 messages, retried on what may pass, and the
//! receipts of what it accepted. Shapes as its documentation gave them on
//! 2026-12-24 (`tests/api/fixtures/expo`).

use std::{collections::HashMap, time::Duration};

use reqwest::{StatusCode, redirect};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use super::receipts::Awaiting;
use crate::remote::{self, Unanswered};

/// The most messages Expo takes in one request.
const BATCH: usize = 100;
/// The most receipts Expo gives in one request.
const RECEIPT_BATCH: usize = 1000;
const TIMEOUT: Duration = Duration::from_secs(10);
/// Shorter than [`TIMEOUT`], so that an Expo that cannot be reached is told
/// apart from one that is slow to answer.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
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
pub(super) enum Outcome {
    /// With the id of its receipt, when Expo gave one.
    Accepted(Option<String>),
    /// Expo did not take it: the phone is no longer registered.
    Gone,
    /// Expo did not take it: sending it again cannot double it.
    /// With the error of its ticket; none when the whole request was refused.
    Refused(Option<ErrorCode>),
    /// Expo may have taken it: sending it again could double it.
    Unknown,
}

/// Why a ticket or a receipt failed. Only this is ever logged of one: Expo's
/// `message` may quote the token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ErrorCode {
    DeviceNotRegistered,
    MessageTooBig,
    MessageRateExceeded,
    MismatchSenderId,
    InvalidCredentials,
    Other,
}

impl ErrorCode {
    /// Whether it is what we send, or how Expo is set up for us, that is wrong.
    pub(super) fn ours(self) -> bool {
        matches!(
            self,
            Self::MessageTooBig | Self::MismatchSenderId | Self::InvalidCredentials
        )
    }
}

/// Log a request Expo refused: an error when it will never take it.
fn refused_request(status: StatusCode, what: &'static str) {
    if status.is_client_error() && status != StatusCode::TOO_MANY_REQUESTS {
        let status = status.as_u16();
        tracing::error!(status, error_kind = status, "{what}");
    } else {
        tracing::warn!(status = status.as_u16(), "{what}");
    }
}

/// What Expo says of one message: its ticket, and later its receipt.
#[derive(Deserialize)]
struct Verdict {
    status: String,
    /// A ticket's receipt id.
    id: Option<String>,
    details: Option<Value>,
}

impl Verdict {
    fn result(&self) -> Result<(), ErrorCode> {
        if self.status == "ok" {
            return Ok(());
        }
        let error = self.details.as_ref().and_then(|d| d.get("error"));
        Err(match error.and_then(Value::as_str) {
            Some("DeviceNotRegistered") => ErrorCode::DeviceNotRegistered,
            Some("MessageTooBig") => ErrorCode::MessageTooBig,
            Some("MessageRateExceeded") => ErrorCode::MessageRateExceeded,
            Some("MismatchSenderId") => ErrorCode::MismatchSenderId,
            Some("InvalidCredentials") => ErrorCode::InvalidCredentials,
            _ => ErrorCode::Other,
        })
    }
}

/// The tickets, in the order the messages were sent.
#[derive(Deserialize)]
struct Tickets {
    data: Vec<Verdict>,
}

/// The receipts Expo has, by id.
#[derive(Deserialize)]
struct Receipts {
    data: HashMap<String, Verdict>,
}

pub(crate) struct Expo {
    http: reqwest::Client,
    send_url: Url,
    receipts_url: Url,
    access_token: SecretString,
    pub(super) awaiting: Awaiting,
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
        #[allow(clippy::expect_used, reason = "a literal relative path always joins")]
        let receipts_url = base
            .join("--/api/v2/push/getReceipts")
            .expect("static path");
        let http = remote::client(
            reqwest::Client::builder()
                .redirect(redirect::Policy::none())
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(TIMEOUT),
        );
        Self {
            http,
            send_url,
            receipts_url,
            access_token,
            awaiting: Awaiting::default(),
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

    /// The receipts Expo has for these ids. An id it has none for yet, or
    /// whose request failed, is absent: asked once, the caller keeps it.
    pub(super) async fn receipts(&self, ids: &[&str]) -> HashMap<String, Result<(), ErrorCode>> {
        #[derive(Serialize)]
        struct Ids<'a> {
            ids: &'a [&'a str],
        }
        let mut receipts = HashMap::new();
        for ids in ids.chunks(RECEIPT_BATCH) {
            let res = match self.post(&self.receipts_url, &Ids { ids }).await {
                Ok(res) if res.status().is_success() => res,
                Ok(res) => {
                    refused_request(res.status(), "Expo refused a receipts request");
                    continue;
                }
                Err(error) => {
                    tracing::warn!(%error, "Expo receipts request failed");
                    continue;
                }
            };
            match answer::<Receipts>(res).await {
                Ok(answer) => {
                    receipts.extend(answer.data.into_iter().map(|(id, v)| (id, v.result())));
                }
                Err(error) => tracing::warn!(%error, "Expo receipts unreadable"),
            }
        }
        receipts
    }

    async fn post(
        &self,
        url: &Url,
        body: &(impl Serialize + ?Sized),
    ) -> Result<reqwest::Response, Unanswered> {
        let request = self
            .http
            .post(url.clone())
            .bearer_auth(self.access_token.expose_secret())
            .json(body);
        remote::send(request).await
    }

    async fn send_batch(&self, batch: &[Envelope<'_>]) -> Vec<Outcome> {
        let refused = || batch.iter().map(|_| Outcome::Refused(None)).collect();
        let mut waits = BACKOFF.iter();
        loop {
            let answer = self.post(&self.send_url, batch).await;
            match answer {
                Ok(res) if res.status().is_success() => return outcomes(res, batch.len()).await,
                Ok(res) => {
                    let status = res.status();
                    refused_request(status, "Expo refused a send");
                    if status != StatusCode::TOO_MANY_REQUESTS && !status.is_server_error() {
                        return refused();
                    }
                }
                Err(error) => {
                    // Past connecting, Expo may have the messages.
                    let may_have_them = !error.never_connected();
                    tracing::warn!(%error, "Expo send failed");
                    if may_have_them {
                        return unknown(batch.len());
                    }
                }
            }
            let Some(wait) = waits.next() else {
                return refused();
            };
            tokio::time::sleep(*wait).await;
        }
    }
}

/// What Expo answered, or why it could not be read, safe to log. The parser's
/// error is not quoted: an answer may name a phone's token.
async fn answer<T: serde::de::DeserializeOwned>(res: reqwest::Response) -> Result<T, String> {
    let body = remote::read(res, remote::ANSWER_BYTES)
        .await
        .map_err(|why| why.to_string())?;
    serde_json::from_slice(&body).map_err(|_| "not the JSON expected".into())
}

/// What is said of `sent` messages Expo may or may not have taken.
fn unknown(sent: usize) -> Vec<Outcome> {
    (0..sent).map(|_| Outcome::Unknown).collect()
}

/// The tickets of a successful answer, one per message of the batch. An answer
/// that cannot be read, or does not have one each, leaves every message
/// unknown.
async fn outcomes(res: reqwest::Response, sent: usize) -> Vec<Outcome> {
    let tickets = match answer::<Tickets>(res).await {
        Ok(answer) if answer.data.len() == sent => answer.data,
        Ok(_) => {
            tracing::warn!("Expo answered with the wrong number of tickets");
            return unknown(sent);
        }
        Err(error) => {
            tracing::warn!(%error, "Expo answer unreadable");
            return unknown(sent);
        }
    };
    tickets
        .into_iter()
        .map(|ticket| match ticket.result() {
            Ok(()) => Outcome::Accepted(ticket.id),
            Err(ErrorCode::DeviceNotRegistered) => Outcome::Gone,
            Err(code) => Outcome::Refused(Some(code)),
        })
        .collect()
}
