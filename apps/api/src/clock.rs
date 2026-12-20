//! The single source of "now" for the app.
//!
//! A concrete value, not a trait: production uses [`Clock::real`] and never
//! moves it; tests call [`Clock::advance`] or [`Clock::set`] on a clone of the
//! same clock held in app state, so expiry logic can be exercised without
//! sleeping.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};

#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// Shift applied to the system time; zero in production.
    offset: Arc<Mutex<Duration>>,
}

impl Clock {
    pub fn real() -> Self {
        Self::default()
    }

    pub fn now(&self) -> DateTime<Utc> {
        Utc::now() + *self.offset.lock().expect("clock lock")
    }

    /// Move time forward (or back, with a negative duration).
    pub fn advance(&self, by: Duration) {
        *self.offset.lock().expect("clock lock") += by;
    }

    /// Make `now()` read `at`, then keep ticking from there.
    pub fn set(&self, at: DateTime<Utc>) {
        *self.offset.lock().expect("clock lock") = at - Utc::now();
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn clones_share_one_adjustable_time() {
        let clock = Clock::real();
        let seen_by_app = clock.clone();
        let start = Utc.with_ymd_and_hms(2030, 1, 1, 0, 0, 0).unwrap();

        clock.set(start);
        clock.advance(Duration::days(30));

        let now = seen_by_app.now();
        let expected = start + Duration::days(30);
        assert!((now - expected).num_seconds().abs() < 5, "got {now}");
    }

    #[test]
    fn real_clock_tracks_system_time() {
        let drift = (Clock::real().now() - Utc::now()).num_seconds().abs();
        assert!(drift < 5);
    }
}
