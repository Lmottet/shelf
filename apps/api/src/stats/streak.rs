//! The Streak: runs of consecutive days on which the owner read, in the
//! Europe/Paris calendar.

use serde::Serialize;
use sqlx::PgPool;
use time::Date;
use utoipa::ToSchema;

use crate::ids::UserId;

/// Runs of consecutive days with reading activity, as day counts.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct Streak {
    /// The run ending today or yesterday (Europe/Paris), otherwise 0.
    current: u32,
    /// The longest run ever.
    longest: u32,
}

/// The days that count toward `owner`'s Streak, ascending and each once: a
/// Progress entry's date, and a Reading's start and finish dates, whatever its
/// outcome. Days after `today` are left out.
pub(super) async fn activity_days(
    db: &PgPool,
    owner: UserId,
    today: Date,
) -> Result<Vec<Date>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT d.day AS "day!"
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           CROSS JOIN LATERAL (
               VALUES (r.started_on), (r.finished_on)
               UNION ALL
               SELECT p.logged_on FROM progress_entries p WHERE p.reading_id = r.id
           ) AS d (day)
           WHERE i.user_id = $1 AND d.day <= $2
           GROUP BY d.day
           ORDER BY d.day"#,
        owner.get(),
        today,
    )
    .fetch_all(db)
    .await
}

/// The runs of consecutive days in `days` (ascending, distinct).
fn runs(days: &[Date]) -> impl DoubleEndedIterator<Item = &[Date]> {
    days.chunk_by(|a, b| a.next_day() == Some(*b))
}

/// The day a run first reached `length` days.
pub(super) fn first_reaching(days: &[Date], length: usize) -> Option<Date> {
    let nth = length.checked_sub(1)?;
    runs(days).find_map(|run| run.get(nth).copied())
}

/// The Streak over `days` (ascending, distinct, none after `today`).
pub(super) fn streak(days: &[Date], today: Date) -> Streak {
    let length = |run: &[Date]| u32::try_from(run.len()).unwrap_or(u32::MAX);
    let alive = |run: &&[Date]| run.last().copied() >= today.previous_day();
    Streak {
        current: runs(days).next_back().filter(alive).map_or(0, length),
        longest: runs(days).map(length).max().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    const TODAY: Date = date!(2026 - 03 - 02);

    fn counts(days: &[Date]) -> (u32, u32) {
        let streak = streak(days, TODAY);
        (streak.current, streak.longest)
    }

    #[test]
    fn a_run_ending_today_is_current() {
        let days = [
            date!(2026 - 02 - 28),
            date!(2026 - 03 - 01),
            date!(2026 - 03 - 02),
        ];
        assert_eq!(counts(&days), (3, 3));
    }

    #[test]
    fn a_run_ending_yesterday_is_still_alive() {
        let days = [date!(2026 - 02 - 28), date!(2026 - 03 - 01)];
        assert_eq!(counts(&days), (2, 2));
    }

    #[test]
    fn a_run_ending_the_day_before_yesterday_is_over() {
        let days = [date!(2026 - 02 - 27), date!(2026 - 02 - 28)];
        assert_eq!(counts(&days), (0, 2));
    }

    #[test]
    fn the_longest_run_is_kept_after_a_break() {
        let days = [
            date!(2025 - 12 - 30),
            date!(2025 - 12 - 31),
            date!(2026 - 01 - 01),
            date!(2026 - 03 - 02),
        ];
        assert_eq!(counts(&days), (1, 3));
    }

    #[test]
    fn no_history_is_no_streak() {
        assert_eq!(counts(&[]), (0, 0));
    }
}
