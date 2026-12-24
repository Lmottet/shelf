//! The single source of "now" for the app.
//!
//! A concrete value, not a trait: production uses [`Clock::real`] and never
//! moves it; tests call [`Clock::advance`] or [`Clock::set`] on a clone of the
//! same clock held in app state, so expiry logic can be exercised without
//! sleeping.

use std::sync::{Arc, Mutex, MutexGuard};

use jiff::{Timestamp, tz::TimeZone};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

static PARIS: TimeZone = jiff::tz::get!("Europe/Paris");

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

    /// The calendar date in Europe/Paris at this instant: the day the Streak
    /// and every "today" a User sees are counted in.
    ///
    /// # Panics
    ///
    /// If the clock reads past the year 9999, which only a test could set.
    #[allow(clippy::expect_used, reason = "only a year past 9999 is out of range")]
    pub(crate) fn today_in_paris(&self) -> Date {
        let now = self.now();
        let instant = Timestamp::from_second(now.unix_timestamp()).expect("now in range");
        let offset = UtcOffset::from_whole_seconds(PARIS.to_offset(instant).seconds())
            .expect("Paris is within a day of UTC");
        now.to_offset(offset).date()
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
    use time::macros::{date, datetime};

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
    fn today_is_the_paris_calendar_date() {
        let clock = Clock::real();
        for (instant, paris) in [
            // Winter, UTC+1.
            (datetime!(2030-01-15 22:30 UTC), date!(2030 - 01 - 15)),
            (datetime!(2030-01-15 23:30 UTC), date!(2030 - 01 - 16)),
            // Summer, UTC+2 (DST).
            (datetime!(2030-07-15 21:30 UTC), date!(2030 - 07 - 15)),
            (datetime!(2030-07-15 22:30 UTC), date!(2030 - 07 - 16)),
        ] {
            clock.set(instant);
            assert_eq!(clock.today_in_paris(), paris, "at {instant}");
        }
    }

    #[test]
    fn real_clock_tracks_system_time() {
        let drift = Clock::real().now() - OffsetDateTime::now_utc();
        assert!(drift.whole_seconds().abs() < 5);
    }
}
