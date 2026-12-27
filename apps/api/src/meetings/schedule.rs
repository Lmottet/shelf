//! The rules of when a Meeting's messages are due that the pushes and the
//! Meeting posts share.

use time::{Duration, OffsetDateTime};

use crate::clock;

/// Changes of start, place or link closer than this are told together.
pub(super) const QUIET: Duration = Duration::minutes(5);
/// The Paris hour of what is sent ahead of a Meeting.
const EVENING: i8 = 20;
const REMINDER_DAYS: i64 = 1;

/// 20:00 in Paris, `days` before the Paris date of the start.
pub(super) fn evening_before(starts_at: OffsetDateTime, days: i64) -> Option<OffsetDateTime> {
    let date = clock::in_paris(starts_at).date();
    clock::paris_at(date.checked_sub(Duration::days(days))?, EVENING)
}

/// When the Reminder of a start set at `schedule_set_at` is due: the evening
/// before, unless that had passed by then.
pub(super) fn reminder_at(
    starts_at: OffsetDateTime,
    schedule_set_at: OffsetDateTime,
) -> Option<OffsetDateTime> {
    evening_before(starts_at, REMINDER_DAYS).filter(|at| *at > schedule_set_at)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn the_evening_is_counted_from_the_paris_date_across_a_dst_change() {
        for (starts_at, days, evening) in [
            // Already 15 March in Paris.
            (
                datetime!(2030-03-14 23:30 UTC),
                1,
                datetime!(2030-03-14 19:00 UTC),
            ),
            // The clocks go back on 27 October.
            (
                datetime!(2030-10-29 18:00 UTC),
                3,
                datetime!(2030-10-26 18:00 UTC),
            ),
            (
                datetime!(2030-10-29 18:00 UTC),
                1,
                datetime!(2030-10-28 19:00 UTC),
            ),
        ] {
            assert_eq!(evening_before(starts_at, days), Some(evening));
        }
    }
}
