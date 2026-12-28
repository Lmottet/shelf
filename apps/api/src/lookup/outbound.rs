//! Outbound HTTP to one provider: spaced calls, a per-call timeout, one retry
//! on 5xx and none on 4xx.

use std::time::Duration;

use reqwest::{StatusCode, redirect::Policy};
use serde::de::DeserializeOwned;
use tokio::{sync::Mutex, time::Instant};
use url::Url;

use super::Answer;
use crate::capped::{self, Unread};

/// Hands out call slots at least `interval` apart, first come first served.
///
/// A waiter holds the lock while it sleeps and books nothing in advance, so
/// one that is cancelled (its lookup ran out of time) leaves no gap behind.
#[derive(Debug)]
pub(super) struct SlotLimiter {
    interval: Duration,
    next: Mutex<Instant>,
}

impl SlotLimiter {
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Mutex::new(Instant::now()),
        }
    }

    /// Wait for the next free slot.
    pub(super) async fn acquire(&self) {
        let mut next = self.next.lock().await;
        tokio::time::sleep_until(*next).await;
        *next = Instant::now() + self.interval;
    }
}

#[derive(Debug)]
pub(super) struct Outbound {
    client: reqwest::Client,
    /// Which provider it is, for the log. The host alone: a URL may hold a key.
    provider: String,
    limiter: SlotLimiter,
    /// See [`Self::search`].
    search: bool,
}

impl Outbound {
    /// Redirects are followed only within `base`'s own host (Open Library
    /// answers `/isbn/..` with a redirect to the edition document).
    pub(super) fn new(
        base: &Url,
        user_agent: String,
        timeout: Duration,
        interval: Duration,
    ) -> Self {
        let provider = base.host_str().unwrap_or_default().to_owned();
        let host = base.host_str().map(str::to_owned);
        #[allow(
            clippy::expect_used,
            reason = "the builder fails only if TLS cannot start"
        )]
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(timeout)
            .redirect(Policy::custom(move |attempt| {
                if attempt.previous().len() < 3 && attempt.url().host_str() == host.as_deref() {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .expect("static reqwest client configuration");
        Self {
            client,
            provider,
            limiter: SlotLimiter::new(interval),
            search: false,
        }
    }

    /// For a search address, which answers every question it takes, "nothing
    /// found" included: a 404 or any other refusal is that provider failing,
    /// neither "does not know" nor something for us to fix.
    pub(super) fn search(self) -> Self {
        Self {
            search: true,
            ..self
        }
    }

    pub(super) async fn get_json<T: DeserializeOwned>(&self, url: Url) -> Answer<T> {
        match self.get_json_cached(url).await {
            Answer::Known((body, _)) => Answer::Known(body),
            Answer::Unknown => Answer::Unknown,
            Answer::Unavailable => Answer::Unavailable,
        }
    }

    /// Like [`Self::get_json`], also returning the response's `Cache-Control`
    /// max-age (`None` when absent, `no-store` or unparsable).
    pub(super) async fn get_json_cached<T: DeserializeOwned>(
        &self,
        url: Url,
    ) -> Answer<(T, Option<Duration>)> {
        let (body, max_age) = match self.get_bytes(url).await {
            Answer::Known(read) => read,
            Answer::Unknown => return Answer::Unknown,
            Answer::Unavailable => return Answer::Unavailable,
        };
        match serde_json::from_slice::<T>(&body) {
            Ok(body) => Answer::Known((body, max_age)),
            Err(e) => {
                tracing::warn!(error = %e, "provider body unreadable");
                Answer::Unavailable
            }
        }
    }

    /// The body as it came, for [`Self::get_json_cached`] and for a provider
    /// that does not answer JSON.
    pub(super) async fn get_bytes(&self, url: Url) -> Answer<(Vec<u8>, Option<Duration>)> {
        for attempt in 0..2 {
            self.limiter.acquire().await;
            let res = match self.client.get(url.clone()).send().await {
                Ok(res) => res,
                Err(e) => {
                    tracing::warn!(error = %e.without_url(), "provider call failed");
                    return Answer::Unavailable;
                }
            };
            let status = res.status();
            if status == StatusCode::NOT_FOUND && !self.search {
                return Answer::Unknown;
            }
            if status.is_server_error() && attempt == 0 {
                continue;
            }
            if !status.is_success() {
                // A key or a request no provider will take is ours to fix.
                if !self.search
                    && matches!(status, StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED)
                {
                    let status = status.as_u16();
                    let provider = &self.provider;
                    let kind = format_args!("{provider}:{status}");
                    tracing::error!(provider, status, error_kind = %kind, "provider refused");
                } else {
                    tracing::warn!(status = status.as_u16(), "provider refused");
                }
                return Answer::Unavailable;
            }
            let max_age = res
                .headers()
                .get(reqwest::header::CACHE_CONTROL)
                .and_then(|v| v.to_str().ok())
                .and_then(max_age);
            return match capped::read(res).await {
                Ok(body) => Answer::Known((body, max_age)),
                Err(Unread::TooLarge) => {
                    tracing::warn!("provider body too large");
                    Answer::Unavailable
                }
                Err(Unread::Failed(e)) => {
                    tracing::warn!(error = %e.without_url(), "provider body read failed");
                    Answer::Unavailable
                }
            };
        }
        Answer::Unavailable
    }
}

/// `max-age` from a `Cache-Control` value; `None` for `no-store`, `no-cache`,
/// a missing or unparsable directive.
fn max_age(value: &str) -> Option<Duration> {
    let mut age = None;
    for directive in value.split(',').map(|d| d.trim().to_ascii_lowercase()) {
        if directive == "no-store" || directive == "no-cache" {
            return None;
        }
        if let Some(secs) = directive.strip_prefix("max-age=") {
            age = secs.trim_matches('"').parse().ok().map(Duration::from_secs);
        }
    }
    age
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_age_is_read_from_cache_control() {
        let secs = |s| Some(Duration::from_secs(s));
        assert_eq!(max_age("public, max-age=3600"), secs(3600));
        assert_eq!(max_age("Max-Age=60, public"), secs(60));
        assert_eq!(max_age("max-age=60, no-store"), None);
        assert_eq!(max_age("private"), None);
        assert_eq!(max_age("max-age=soon"), None);
    }

    #[tokio::test]
    async fn timing_slots_are_spaced_by_the_interval() {
        let limiter = SlotLimiter::new(Duration::from_millis(60));
        let started = std::time::Instant::now();
        for _ in 0..3 {
            limiter.acquire().await;
        }
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(120), "{took:?}");
        assert!(took < Duration::from_millis(600), "{took:?}");
    }

    proptest::proptest! {
        #[test]
        fn no_header_makes_max_age_panic(value in proptest::prelude::any::<String>()) {
            max_age(&value);
        }
    }
}
