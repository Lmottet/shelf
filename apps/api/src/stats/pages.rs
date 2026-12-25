//! Pages read: what the owner gained in each Reading, day by day, out of its
//! Progress entries and its finish, against the Edition's current Length.
//! Stats and Badges both add these up.

use std::collections::BTreeMap;

use sqlx::PgPool;
use time::Date;

use crate::{
    editions::Length,
    ids::UserId,
    progress::ProgressUnit,
    readings::history::{self, ReadingEntries},
};

/// The pages one Reading gained on one day, never zero.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Gain {
    pub(super) on: Date,
    pub(super) pages: i64,
}

/// Everything `owner` ever gained, oldest day first: one Gain per Reading per
/// day, future dates included. A period is cut out of the result, never out of
/// the entries, since each gain depends on the ones before it.
pub(super) async fn gains(db: &PgPool, owner: UserId) -> Result<Vec<Gain>, sqlx::Error> {
    let readings = history::logged(db, owner).await?;
    let mut gains: Vec<Gain> = readings.iter().flat_map(daily_gains).collect();
    gains.sort_by_key(|gain| gain.on);
    Ok(gains)
}

/// How many pages into the book a position is. `None` while the page count or
/// the unit's own Length is unknown.
fn point(unit: ProgressUnit, position: i32, length: Length) -> Option<i64> {
    let pages = i64::from(length.page_count?);
    unit.done_out_of(position, unit.of_length(length), pages)
}

/// Each entry gains what it goes past the furthest point so far, and a finish
/// gains the rest of the book. Without a page count there is nothing to gain.
fn daily_gains(reading: &ReadingEntries) -> Vec<Gain> {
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
    use crate::readings::history::Entry;
    use ProgressUnit::{Chapter, Page, RemainingMinutes};
    use time::macros::date;
    use uuid::Uuid;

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

    fn reading(length: Length, finished_on: Option<Date>, pages: &[(i32, Date)]) -> ReadingEntries {
        ReadingEntries {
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

    fn gained(reading: &ReadingEntries) -> Vec<(Date, i64)> {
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
        let read = ReadingEntries {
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
