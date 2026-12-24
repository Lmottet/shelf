//! Pages read: what the owner gained in each Reading, day by day, out of its
//! Progress entries and its finish, against the Edition's current Length.
//! Stats and Badges both add these up.

use std::collections::BTreeMap;

use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

use crate::{editions::Length, ids::UserId, progress::ProgressUnit};

/// The pages one Reading gained on one day, never zero.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Gain {
    pub(super) on: Date,
    pub(super) pages: i64,
}

struct Entry {
    unit: ProgressUnit,
    position: i32,
    on: Date,
}

/// What one Reading's pages are worked out from.
struct History {
    id: Uuid,
    /// The Edition's, as it is now.
    length: Length,
    /// Set only when the outcome is finished.
    finished_on: Option<Date>,
    /// By day, then in the order they were logged.
    entries: Vec<Entry>,
}

/// Everything `owner` ever gained, oldest day first: one Gain per Reading per
/// day, future dates included. A period is cut out of the result, never out of
/// the entries, since each gain depends on the ones before it.
pub(super) async fn gains(db: &PgPool, owner: UserId) -> Result<Vec<Gain>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.id,
                  CASE WHEN r.outcome = 'finished' THEN r.finished_on END
                      AS "finished_on: Date",
                  e.page_count, e.chapter_count, e.duration_minutes,
                  p.unit AS "unit?: ProgressUnit",
                  p.position AS "position?",
                  p.logged_on AS "logged_on?: Date"
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           JOIN editions e ON e.id = i.edition_id
           LEFT JOIN progress_entries p ON p.reading_id = r.id
           WHERE i.user_id = $1
           ORDER BY r.id, p.logged_on, p.created_at, p.id"#,
        owner.get(),
    )
    .fetch_all(db)
    .await?;

    let mut readings: Vec<History> = Vec::new();
    for row in rows {
        if readings.last().is_none_or(|r| r.id != row.id) {
            readings.push(History {
                id: row.id,
                length: Length {
                    page_count: row.page_count,
                    chapter_count: row.chapter_count,
                    duration_minutes: row.duration_minutes,
                },
                finished_on: row.finished_on,
                entries: Vec::new(),
            });
        }
        // All three are null on a Reading without entries.
        if let (Some(reading), Some(unit), Some(position), Some(on)) =
            (readings.last_mut(), row.unit, row.position, row.logged_on)
        {
            reading.entries.push(Entry { unit, position, on });
        }
    }

    let mut gains: Vec<Gain> = readings.iter().flat_map(daily_gains).collect();
    gains.sort_by_key(|gain| gain.on);
    Ok(gains)
}

/// How many pages into the book a position is, in exact integer arithmetic,
/// rounded down and held within the book. `None` while the page count or the
/// unit's own Length is unknown.
fn point(unit: ProgressUnit, position: i32, length: Length) -> Option<i64> {
    let pages = i64::from(length.page_count?);
    let whole = i64::from(unit.of_length(length).filter(|l| *l > 0)?);
    let position = i64::from(position);
    let point = match unit {
        ProgressUnit::Page => position,
        // The chapter being read is not finished.
        ProgressUnit::Chapter => (position - 1) * pages / whole,
        ProgressUnit::RemainingMinutes => (whole - position) * pages / whole,
    };
    Some(point.clamp(0, pages))
}

/// Each entry gains what it goes past the furthest point so far, and a finish
/// gains the rest of the book. Without a page count there is nothing to gain.
fn daily_gains(reading: &History) -> Vec<Gain> {
    let Some(page_count) = reading.length.page_count.map(i64::from) else {
        return Vec::new();
    };
    let points = reading
        .entries
        .iter()
        .filter_map(|e| Some((e.on, point(e.unit, e.position, reading.length)?)));
    let finish = reading.finished_on.map(|on| (on, page_count));

    let mut furthest = 0;
    let mut days = BTreeMap::new();
    for (on, point) in points.chain(finish) {
        if point > furthest {
            *days.entry(on).or_insert(0) += point - furthest;
            furthest = point;
        }
    }
    days.into_iter()
        .map(|(on, pages)| Gain { on, pages })
        .collect()
}

/// The first day on which the running total of `daily` amounts, oldest day
/// first, reaches `target`.
pub(super) fn day_reaching(
    daily: impl IntoIterator<Item = (Date, i64)>,
    target: i64,
) -> Option<Date> {
    let mut total = 0;
    daily.into_iter().find_map(|(day, amount)| {
        total += amount;
        (total >= target).then_some(day)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ProgressUnit::{Chapter, Page, RemainingMinutes};
    use time::macros::date;

    const LENGTH: Length = Length {
        page_count: Some(100),
        chapter_count: Some(3),
        duration_minutes: Some(600),
    };
    const UNKNOWN: Length = Length {
        page_count: None,
        chapter_count: None,
        duration_minutes: None,
    };

    #[test]
    fn a_page_is_its_own_point() {
        assert_eq!(point(Page, 42, LENGTH), Some(42));
    }

    #[test]
    fn a_chapter_counts_those_before_it_rounded_down() {
        assert_eq!(point(Chapter, 1, LENGTH), Some(0));
        assert_eq!(point(Chapter, 2, LENGTH), Some(33));
        assert_eq!(point(Chapter, 3, LENGTH), Some(66));
    }

    #[test]
    fn remaining_minutes_count_the_part_listened_rounded_down() {
        assert_eq!(point(RemainingMinutes, 600, LENGTH), Some(0));
        assert_eq!(point(RemainingMinutes, 401, LENGTH), Some(33));
        assert_eq!(point(RemainingMinutes, 0, LENGTH), Some(100));
    }

    #[test]
    fn a_small_step_through_a_long_book_loses_no_pages() {
        let long = Length {
            page_count: Some(100_000),
            chapter_count: None,
            duration_minutes: Some(100_000),
        };
        assert_eq!(point(RemainingMinutes, 99_999, long), Some(1));
        assert_eq!(point(RemainingMinutes, 0, long), Some(100_000));
    }

    #[test]
    fn a_point_stays_within_the_book() {
        // Lengths corrected below what was logged.
        assert_eq!(point(Page, 250, LENGTH), Some(100));
        assert_eq!(point(Chapter, 9, LENGTH), Some(100));
        assert_eq!(point(RemainingMinutes, 900, LENGTH), Some(0));
    }

    #[test]
    fn an_unknown_length_gives_no_point() {
        for unit in [Page, Chapter, RemainingMinutes] {
            assert_eq!(point(unit, 2, UNKNOWN), None);
        }
        let pages_only = Length {
            page_count: Some(100),
            ..UNKNOWN
        };
        assert_eq!(point(Chapter, 2, pages_only), None);
        assert_eq!(point(RemainingMinutes, 2, pages_only), None);
        let no_page_count = Length {
            page_count: None,
            ..LENGTH
        };
        assert_eq!(point(Chapter, 2, no_page_count), None);
    }

    fn reading(length: Length, finished_on: Option<Date>, pages: &[(i32, Date)]) -> History {
        History {
            id: Uuid::nil(),
            length,
            finished_on,
            entries: pages
                .iter()
                .map(|&(position, on)| Entry {
                    unit: Page,
                    position,
                    on,
                })
                .collect(),
        }
    }

    fn gained(reading: &History) -> Vec<(Date, i64)> {
        daily_gains(reading)
            .iter()
            .map(|g| (g.on, g.pages))
            .collect()
    }

    const FIRST: Date = date!(2026 - 01 - 01);
    const SECOND: Date = date!(2026 - 01 - 02);

    #[test]
    fn gains_of_one_day_are_added_up_with_the_finish() {
        let entries = [(10, FIRST), (30, FIRST), (20, SECOND), (40, SECOND)];
        let read = reading(LENGTH, Some(SECOND), &entries);
        assert_eq!(gained(&read), [(FIRST, 30), (SECOND, 70)]);
    }

    #[test]
    fn a_book_without_a_page_count_gains_nothing() {
        let read = reading(UNKNOWN, Some(SECOND), &[(10, FIRST)]);
        assert_eq!(gained(&read), []);
    }

    #[test]
    fn a_finish_without_a_convertible_entry_gains_the_whole_book() {
        let pages_only = Length {
            page_count: Some(100),
            ..UNKNOWN
        };
        let read = History {
            entries: vec![Entry {
                unit: Chapter,
                position: 2,
                on: FIRST,
            }],
            ..reading(pages_only, Some(SECOND), &[])
        };
        assert_eq!(gained(&read), [(SECOND, 100)]);
    }

    #[test]
    fn a_target_is_reached_on_the_first_day_the_total_gets_there() {
        let daily = [(FIRST, 5), (SECOND, 5)];
        assert_eq!(day_reaching(daily, 5), Some(FIRST));
        assert_eq!(day_reaching(daily, 6), Some(SECOND));
        assert_eq!(day_reaching(daily, 11), None);
    }
}
