//! The single source of "now" for the app.
//!
//! A concrete value, not a trait: production uses [`Clock::real`] and never
//! moves it; tests call [`Clock::advance`] or [`Clock::set`] on a clone of the
//! same clock held in app state, so expiry logic can be exercised without
//! sleeping.

use std::sync::{Arc, Mutex, MutexGuard};

use time::{Duration, OffsetDateTime};

#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// Shift applied to the system time; zero in production.
    offset: Arc<Mutex<Duration>>,
}

impl Clock {
    pub fn real() -> Self {
        Self::default()
    }

    pub fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc() + *self.offset()
    }

    /// Move time forward (or back, with a negative duration).
    pub fn advance(&self, by: Duration) {
        *self.offset() += by;
    }

    /// Make `now()` read `at`, then keep ticking from there.
    pub fn set(&self, at: OffsetDateTime) {
        *self.offset() = at - OffsetDateTime::now_utc();
    }

    #[allow(clippy::expect_used, reason = "nothing panics while the lock is held")]
    fn offset(&self) -> MutexGuard<'_, Duration> {
        self.offset.lock().expect("clock lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_one_adjustable_time() {
        let clock = Clock::real();
        let seen_by_app = clock.clone();
        let start = OffsetDateTime::from_unix_timestamp(1_893_456_000).unwrap(); // 2030-01-01

        clock.set(start);
        clock.advance(Duration::days(30));

        let drift = seen_by_app.now() - (start + Duration::days(30));
        assert!(drift.whole_seconds().abs() < 5, "drift {drift}");
    }

    #[test]
    fn real_clock_tracks_system_time() {
        let drift = Clock::real().now() - OffsetDateTime::now_utc();
        assert!(drift.whole_seconds().abs() < 5);
    }
}
