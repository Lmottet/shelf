//! Pages read: what the owner gained in each Reading, day by day, out of its
//! Progress entries and its finish, against the Edition's current Length.
//! Stats and Badges both add these up.

use std::collections::BTreeMap;

use time::Date;

use crate::{
    editions::Length,
    progress::ProgressUnit,
    readings::history::{Entry, History},
};

/// The pages one Reading gained on one day, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gain {
    pub(super) on: Date,
    pub(super) pages: i64,
}

/// Everything ever gained in `history`, oldest day first: one Gain per Reading
/// per day, future dates included. A period is cut out of the result, never out
/// of the entries, since each gain depends on the ones before it.
pub(super) fn gains(history: &History) -> Vec<Gain> {
    let mut gains: Vec<Gain> = history
        .readings
        .iter()
        .flat_map(|r| daily_gains(r.length, r.finished(), &r.entries))
        .collect();
    gains.sort_by_key(|gain| gain.on);
    gains
}

/// What finishes on an unknown date gained: the part of each book its entries
/// did not reach. It is gained on no known day, so it counts over all time
/// only, outside [`gains`].
pub(super) fn undated(history: &History) -> i64 {
    history
        .readings
        .iter()
        .filter(|r| r.finished_on_unknown_date())
        .filter_map(|r| {
            let page_count = i64::from(r.length.page_count?);
            let points = r.entries.iter();
            let furthest = points
                .filter_map(|e| point(e.unit, e.position, r.length))
                .max();
            Some((page_count - furthest.unwrap_or(0)).max(0))
        })
        .sum()
}

/// How many pages into the book a position is. `None` while the page count or
/// the unit's own Length is unknown.
fn point(unit: ProgressUnit, position: i32, length: Length) -> Option<i64> {
    let pages = i64::from(length.page_count?);
    unit.done_out_of(position, unit.of_length(length), pages)
}

/// Each entry gains what it goes past the furthest point so far, and a finish
/// gains the rest of the book. Without a page count there is nothing to gain.
fn daily_gains(length: Length, finished: Option<Date>, entries: &[Entry]) -> Vec<Gain> {
    let Some(page_count) = length.page_count.map(i64::from) else {
        return Vec::new();
    };
    let points = entries
        .iter()
        .filter_map(|e| Some((e.on, point(e.unit, e.position, length)?)));
    let finish = finished.map(|on| (on, page_count));

    past_furthest(points.chain(finish))
        .into_iter()
        .map(|(on, pages)| Gain { on, pages })
        .collect()
}

/// What each point goes past the furthest one before it, from zero, added up by
/// day. `points` come in the order they were reached.
pub(super) fn past_furthest<D: Ord>(
    points: impl IntoIterator<Item = (D, i64)>,
) -> BTreeMap<D, i64> {
    let mut furthest = 0;
    let mut days = BTreeMap::new();
    for (on, point) in points {
        if point > furthest {
            *days.entry(on).or_insert(0) += point - furthest;
            furthest = point;
        }
    }
    days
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

    fn gained(length: Length, finished: Option<Date>, entries: &[Entry]) -> Vec<(Date, i64)> {
        daily_gains(length, finished, entries)
            .iter()
            .map(|g| (g.on, g.pages))
            .collect()
    }

    fn pages(logged: &[(i32, Date)]) -> Vec<Entry> {
        logged
            .iter()
            .map(|&(position, on)| Entry {
                unit: Page,
                position,
                on,
            })
            .collect()
    }

    const FIRST: Date = date!(2026 - 01 - 01);
    const SECOND: Date = date!(2026 - 01 - 02);

    #[test]
    fn gains_of_one_day_are_added_up_with_the_finish() {
        let entries = [(10, FIRST), (30, FIRST), (20, SECOND), (40, SECOND)];
        let read = gained(LENGTH, Some(SECOND), &pages(&entries));
        assert_eq!(read, [(FIRST, 30), (SECOND, 70)]);
    }

    #[test]
    fn a_book_without_a_page_count_gains_nothing() {
        let read = gained(UNKNOWN, Some(SECOND), &pages(&[(10, FIRST)]));
        assert_eq!(read, []);
    }

    #[test]
    fn a_finish_without_a_convertible_entry_gains_the_whole_book() {
        let pages_only = Length {
            page_count: Some(100),
            ..UNKNOWN
        };
        let chapter = Entry {
            unit: Chapter,
            position: 2,
            on: FIRST,
        };
        let read = gained(pages_only, Some(SECOND), &[chapter]);
        assert_eq!(read, [(SECOND, 100)]);
    }

    #[test]
    fn a_target_is_reached_on_the_first_day_the_total_gets_there() {
        let daily = [(FIRST, 5), (SECOND, 5)];
        assert_eq!(day_reaching(daily, 5), Some(FIRST));
        assert_eq!(day_reaching(daily, 6), Some(SECOND));
        assert_eq!(day_reaching(daily, 11), None);
    }
}
