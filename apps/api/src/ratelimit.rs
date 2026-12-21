//! In-memory per-key token bucket. State resets on restart (accepted).

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::{HeaderMap, Request};

use crate::error::ApiError;

#[derive(Debug)]
pub struct RateLimiter {
    burst: f64,
    refill_per_sec: f64,
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
}

const MAX_KEYS: usize = 10_000;

impl RateLimiter {
    pub fn new(burst: u32, refill_every: Duration) -> Self {
        Self {
            burst: f64::from(burst),
            refill_per_sec: 1.0 / refill_every.as_secs_f64(),
            buckets: Mutex::default(),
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
        let mut buckets = self.buckets.lock().expect("limiter lock");
        if buckets.len() >= MAX_KEYS {
            let (burst, rate) = (self.burst, self.refill_per_sec);
            buckets.retain(|_, (tokens, at)| {
                tokens.min(burst) + at.elapsed().as_secs_f64() * rate < burst
            });
        }
        let (tokens, at) = buckets.entry(key.to_string()).or_insert((self.burst, now));
        *tokens = (*tokens + at.elapsed().as_secs_f64() * self.refill_per_sec).min(self.burst);
        *at = now;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            let wait = (1.0 - *tokens) / self.refill_per_sec;
            Err(ApiError::RateLimited {
                // Round up: a client that waits exactly this long must get a token.
                retry_after_secs: wait.ceil().max(1.0) as u64,
            })
        }
    }
}

/// The client IP behind Render's proxy: the rightmost `X-Forwarded-For` entry
/// (the one our own proxy appended), else the socket peer, else "unknown".
pub fn client_ip<B>(req: &Request<B>) -> String {
    forwarded_ip(req.headers())
        .or_else(|| {
            req.extensions()
                .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
                .map(|c| c.0.ip().to_string())
        })
        .unwrap_or_else(|| "unknown".into())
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
}
