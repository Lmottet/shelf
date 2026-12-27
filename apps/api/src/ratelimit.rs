//! In-memory per-key token bucket. State resets on restart (accepted).
//!
//! Memory is bounded: past `MAX_KEYS` keys, buckets back at full burst
//! (indistinguishable from new) are swept, at most once per
//! `SWEEP_EVERY`; keys that still do not fit share one overflow bucket,
//! so a flood of new keys is limited together instead of growing the map.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::http::{HeaderMap, Request};
use time::OffsetDateTime;

use crate::error::ApiError;

#[derive(Debug)]
pub struct RateLimiter {
    burst: f64,
    refill_per_sec: f64,
    state: Mutex<Buckets>,
}

#[derive(Debug, Default)]
struct Buckets {
    by_key: HashMap<String, (f64, Instant)>,
    overflow: Option<(f64, Instant)>,
    last_sweep: Option<Instant>,
}

const MAX_KEYS: usize = 10_000;
const SWEEP_EVERY: Duration = Duration::from_secs(1);

impl RateLimiter {
    pub fn new(burst: u32, refill_every: Duration) -> Self {
        Self {
            burst: f64::from(burst),
            refill_per_sec: 1.0 / refill_every.as_secs_f64(),
            state: Mutex::default(),
        }
    }

    /// 10 requests of burst, then one every 6 s (10 per minute) per IP.
    pub fn auth_default() -> Self {
        Self::new(10, Duration::from_secs(6))
    }

    /// Global per-IP: burst of 50, then 10 requests per second.
    pub fn ip_default() -> Self {
        Self::new(50, Duration::from_millis(100))
    }

    /// 30 lookups of burst, then one every 2 s (30 per minute) per User.
    pub fn lookup_default() -> Self {
        Self::new(30, Duration::from_secs(2))
    }

    /// Spend a token, or refuse and say when to retry.
    pub fn check(&self, key: &str) -> Result<(), ApiError> {
        let now = Instant::now();
        // Nothing panics while the lock is held; a poisoned one still holds
        // consistent buckets.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let state = &mut *state;
        let full = state.by_key.len() >= MAX_KEYS && !state.by_key.contains_key(key);
        if full && state.last_sweep.is_none_or(|at| now - at >= SWEEP_EVERY) {
            let (burst, rate) = (self.burst, self.refill_per_sec);
            state.by_key.retain(|_, (tokens, at)| {
                *tokens + now.duration_since(*at).as_secs_f64() * rate < burst
            });
            state.last_sweep = Some(now);
        }
        let bucket = if state.by_key.len() < MAX_KEYS || state.by_key.contains_key(key) {
            state
                .by_key
                .entry(key.to_string())
                .or_insert((self.burst, now))
        } else {
            state.overflow.get_or_insert((self.burst, now))
        };
        let (tokens, at) = (&mut bucket.0, &mut bucket.1);
        *tokens = (*tokens + at.elapsed().as_secs_f64() * self.refill_per_sec).min(self.burst);
        *at = now;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            let wait = (1.0 - *tokens) / self.refill_per_sec;
            Err(ApiError::RateLimited {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "at least 1, and `as` saturates"
                )]
                // Round up: a client that waits exactly this long must get a token.
                retry_after_secs: wait.ceil().max(1.0) as u64,
            })
        }
    }
}

/// At most `most` in any `window` per key, which a bucket that refills cannot
/// promise. Its times are the caller's. Keys are never more than the Users.
#[derive(Debug)]
pub(crate) struct WindowLimiter {
    most: usize,
    window: time::Duration,
    spent: Mutex<HashMap<String, VecDeque<OffsetDateTime>>>,
}

impl WindowLimiter {
    /// 10 Library commands in any minute per User.
    pub(crate) fn library_commands_default() -> Self {
        Self {
            most: 10,
            window: time::Duration::MINUTE,
            spent: Mutex::default(),
        }
    }

    /// Count one at `now`, or refuse, count nothing and say after how many
    /// seconds one is let through.
    pub(crate) fn check(&self, key: &str, now: OffsetDateTime) -> Result<(), u64> {
        // Each change is one push or removal.
        let mut spent = self.spent.lock().unwrap_or_else(PoisonError::into_inner);
        let past = now - self.window;
        spent.retain(|_, times| {
            times.retain(|at| *at > past);
            !times.is_empty()
        });
        let times = spent.entry(key.to_owned()).or_default();
        match times.front() {
            Some(&oldest) if times.len() >= self.most => {
                let wait = (oldest - past).as_seconds_f64().ceil().max(1.0);
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "at least 1, and `as` saturates"
                )]
                Err(wait as u64)
            }
            _ => {
                times.push_back(now);
                Ok(())
            }
        }
    }
}

/// The client IP behind Render's edge: `CF-Connecting-IP`, which Cloudflare
/// sets on the requests it passes on (ADR 0009). Without it, the rightmost
/// `X-Forwarded-For` entry, else the socket peer, else "unknown".
pub(crate) fn client_ip<B>(req: &Request<B>) -> String {
    cloudflare_ip(req.headers())
        .or_else(|| forwarded_ip(req.headers()))
        .or_else(|| {
            req.extensions()
                .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
                .map(|c| c.0.ip().to_string())
        })
        .unwrap_or_else(|| "unknown".into())
}

fn cloudflare_ip(headers: &HeaderMap) -> Option<String> {
    let ip = headers.get("cf-connecting-ip")?.to_str().ok()?.trim();
    (!ip.is_empty()).then(|| ip.to_string())
}

fn forwarded_ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .rfind(|s| !s.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_limits() {
        for (limiter, burst, per_sec) in [
            (RateLimiter::auth_default(), 10.0, 1.0 / 6.0),
            (RateLimiter::ip_default(), 50.0, 10.0),
            (RateLimiter::lookup_default(), 30.0, 0.5),
        ] {
            assert_eq!(limiter.burst, burst);
            assert!((limiter.refill_per_sec - per_sec).abs() < 1e-9);
        }
    }

    fn request(forwarded: &[&str], peer: Option<&str>) -> Request<()> {
        let mut req = Request::new(());
        for value in forwarded {
            req.headers_mut()
                .append("x-forwarded-for", value.parse().unwrap());
        }
        if let Some(peer) = peer {
            let addr: std::net::SocketAddr = peer.parse().unwrap();
            req.extensions_mut()
                .insert(axum::extract::ConnectInfo(addr));
        }
        req
    }

    #[test]
    fn the_forwarded_ip_is_the_rightmost_entry() {
        for (values, want) in [
            (&["1.1.1.1"][..], Some("1.1.1.1")),
            (&["1.1.1.1, 2.2.2.2"], Some("2.2.2.2")),
            (&["1.1.1.1", "3.3.3.3"], Some("3.3.3.3")),
            (&["1.1.1.1 , 2.2.2.2 , "], Some("2.2.2.2")),
            (&[""], None),
            (&[], None),
        ] {
            let got = forwarded_ip(request(values, None).headers());
            assert_eq!(got.as_deref(), want, "{values:?}");
        }
    }

    #[test]
    fn the_client_is_the_one_cloudflare_names() {
        let peer = Some("9.9.9.9:443");
        let named = |value: &str| {
            let mut req = request(&["1.1.1.1, 2.2.2.2"], peer);
            req.headers_mut()
                .insert("cf-connecting-ip", value.parse().unwrap());
            client_ip(&req)
        };
        assert_eq!(named("3.3.3.3"), "3.3.3.3");
        assert_eq!(named(" "), "2.2.2.2", "an empty value names nobody");
    }

    #[test]
    fn without_cloudflare_the_client_is_the_forwarded_ip_else_the_peer_else_unknown() {
        let peer = Some("9.9.9.9:443");
        assert_eq!(client_ip(&request(&["1.1.1.1"], peer)), "1.1.1.1");
        assert_eq!(client_ip(&request(&[], peer)), "9.9.9.9");
        assert_eq!(client_ip(&request(&[], None)), "unknown");
    }

    #[test]
    fn bursts_then_refuses_with_a_retry_hint() {
        let l = RateLimiter::new(3, Duration::from_secs(60));
        for _ in 0..3 {
            assert!(l.check("a").is_ok());
        }
        let refusal = l.check("a").unwrap_err();
        assert!(
            matches!(refusal, ApiError::RateLimited { retry_after_secs } if (58..=60).contains(&retry_after_secs)),
            "{refusal}"
        );
        assert!(l.check("b").is_ok(), "keys are independent");
    }

    #[test]
    fn a_full_map_drops_only_the_buckets_that_refilled() {
        let l = RateLimiter::new(2, Duration::from_secs(10));
        let now = Instant::now();
        let ago = |secs| now.checked_sub(Duration::from_secs(secs)).expect("uptime");
        {
            let mut state = l.state.lock().unwrap();
            // Empty a minute ago: full again. Empty 5 s ago: half a token.
            for i in 1..MAX_KEYS {
                state.by_key.insert(format!("idle{i}"), (0.0, ago(60)));
            }
            state.by_key.insert("spent".into(), (0.0, ago(5)));
            state.last_sweep = Some(ago(2));
        }
        assert!(l.check("new").is_ok());
        let state = l.state.lock().unwrap();
        let mut kept: Vec<&str> = state.by_key.keys().map(String::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["new", "spent"]);
    }

    #[test]
    fn a_map_with_room_is_not_swept() {
        let l = RateLimiter::new(2, Duration::from_secs(10));
        assert!(l.check("a").is_ok());
        assert!(l.state.lock().unwrap().last_sweep.is_none());
    }

    #[test]
    fn a_flood_of_new_keys_shares_one_bucket_instead_of_growing_the_map() {
        let l = RateLimiter::new(2, Duration::from_secs(60));
        for i in 0..MAX_KEYS {
            assert!(l.check(&format!("k{i}")).is_ok());
        }
        // Every bucket was spent, so the sweep frees nothing.
        assert!(l.check("new-1").is_ok());
        assert!(l.check("new-2").is_ok());
        assert!(l.check("new-3").is_err(), "the overflow bucket is shared");
        assert_eq!(l.state.lock().unwrap().by_key.len(), MAX_KEYS);
        assert!(l.check("k0").is_ok(), "a known key keeps its own bucket");
    }
}
