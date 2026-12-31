//! A value read from the database and held for the bot, so that a message or a
//! command does not cost a query. Read again once it is 5 minutes old, when
//! someone asks; nothing reloads it on its own.
//!
//! Why it is out of date decides what a failed read means. Old by age, or
//! [`stale`](Reloading::stale): what is held still serves. Forgotten
//! ([`forget`](Reloading::forget)), because acting on it could break what
//! someone just asked for, or never read: the failure is the caller's.

use std::{sync::Arc, time::Duration as Elapsed};

use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;
use tracing::Instrument;

use crate::{clock::Clock, error::log_failure, middleware::logging_panic};

const RELOAD_AFTER: Duration = Duration::minutes(5);

/// How long a read may take while there is something to serve instead. Under
/// the time a command has to answer, which would otherwise end it first.
const WAIT_WITH_A_COPY: Elapsed = Elapsed::from_secs(1);

/// Do what follows a committed change in a task of its own, so that a request
/// that is dropped cannot leave the bot on the old data. It is waited for up to
/// `wait`; neither a timeout nor a panic in it fails the request.
pub(super) async fn see_through(
    wait: Elapsed,
    what: &'static str,
    follows: impl Future<Output = ()> + Send + 'static,
) {
    // What the task logs is still a line of the request that made the change.
    let task = tokio::spawn(logging_panic(what, follows).in_current_span());
    let _ = tokio::time::timeout(wait, task).await;
}

/// Locked while reading, so that a read started before a change cannot store
/// what it read after the change was announced.
#[derive(Debug)]
pub(super) struct Reloading<T>(Mutex<Held<T>>);

#[derive(Debug)]
struct Held<T> {
    /// `None` until something was read, and once forgotten.
    value: Option<Arc<T>>,
    /// `None` when it must be read again.
    read_at: Option<OffsetDateTime>,
}

impl<T> Default for Reloading<T> {
    fn default() -> Self {
        Self(Mutex::new(Held {
            value: None,
            read_at: None,
        }))
    }
}

impl<T> Reloading<T> {
    /// What is held is wrong: nothing serves until it is read again.
    pub(super) async fn forget(&self) {
        let mut held = self.0.lock().await;
        held.value = None;
        held.read_at = None;
    }

    /// What is held is behind: it serves only if it cannot be read again.
    pub(super) async fn stale(&self) {
        self.0.lock().await.read_at = None;
    }

    /// The value, read with `read` first when that is due. `compare` is given
    /// what was held and what replaces it.
    pub(super) async fn get<R: Future<Output = Result<T, sqlx::Error>>>(
        &self,
        clock: &Clock,
        read: impl FnOnce() -> R,
        compare: impl FnOnce(&T, &T),
    ) -> Result<Arc<T>, sqlx::Error> {
        let mut held = self.0.lock().await;
        let now = clock.now();
        if let Some(value) = &held.value
            && held.read_at.is_some_and(|at| now - at < RELOAD_AFTER)
        {
            return Ok(value.clone());
        }
        let fresh = match &held.value {
            None => read().await,
            Some(_) => tokio::time::timeout(WAIT_WITH_A_COPY, read())
                .await
                .unwrap_or(Err(sqlx::Error::PoolTimedOut)),
        };
        match fresh {
            Ok(fresh) => {
                if let Some(value) = &held.value {
                    compare(value, &fresh);
                }
                let fresh = Arc::new(fresh);
                held.value = Some(fresh.clone());
                held.read_at = Some(now);
                Ok(fresh)
            }
            // Better what was there than nothing; the next caller tries again.
            Err(error) => match &held.value {
                Some(value) => {
                    log_failure!(&error, "Discord data not reloaded");
                    Ok(value.clone())
                }
                None => Err(error),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, Elapsed, RELOAD_AFTER, Reloading};

    async fn get(held: &Reloading<u8>, clock: &Clock, read: Result<u8, sqlx::Error>) -> Option<u8> {
        let value = held.get(clock, || async { read }, |_, _| {}).await;
        value.ok().map(|value| *value)
    }

    fn down() -> Result<u8, sqlx::Error> {
        Err(sqlx::Error::PoolTimedOut)
    }

    #[tokio::test]
    async fn an_old_or_stale_copy_serves_when_it_cannot_be_read_and_a_forgotten_one_does_not() {
        let (held, clock) = (Reloading::default(), Clock::real());
        assert_eq!(get(&held, &clock, down()).await, None);
        assert_eq!(get(&held, &clock, Ok(1)).await, Some(1));
        assert_eq!(get(&held, &clock, Ok(2)).await, Some(1), "not due");

        clock.advance(RELOAD_AFTER);
        assert_eq!(get(&held, &clock, down()).await, Some(1));
        assert_eq!(get(&held, &clock, Ok(2)).await, Some(2));

        held.stale().await;
        assert_eq!(get(&held, &clock, down()).await, Some(2));

        held.forget().await;
        assert_eq!(get(&held, &clock, down()).await, None);
    }

    #[tokio::test]
    async fn timing_a_read_that_hangs_gives_way_to_the_copy() {
        let (held, clock) = (Reloading::default(), Clock::real());
        assert_eq!(get(&held, &clock, Ok(1)).await, Some(1));
        held.stale().await;

        let hanging = held.get(&clock, std::future::pending, |_, _| {});
        let served = tokio::time::timeout(Elapsed::from_secs(5), hanging).await;

        assert_eq!(served.ok().and_then(Result::ok).map(|v| *v), Some(1));
    }
}
