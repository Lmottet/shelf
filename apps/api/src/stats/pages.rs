//! Pages read: what the owner gained in each Reading, day by day, out of its
//! Progress entries and its finish, against the Edition's current Length.
//! Stats and Badges both add these up.

use std::collections::BTreeMap;

use time::Date;

use super::Period;
use crate::{
    editions::Length,
    progress::ProgressUnit,
    readings::history::{Entry, Finish, History},
};

/// The pages one Reading gained on one day, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gain {
    pub(super) on: Date,
    pub(super) pages: i64,
}

/// Pages gained over some stretch of a history.
pub(super) struct Pages {
    /// One Gain per Reading per day, oldest day first.
    dated: Vec<Gain>,
    /// What finishes on an unknown date gained: the part of each book its
    /// entries did not reach. It is gained on no known day.
    undated: i64,
}

impl Pages {
    /// Everything ever gained in `history`, days after today included.
    pub(super) fn of(history: &History) -> Self {
        let (mut dated, mut undated) = (Vec::new(), 0);
        for reading in &history.readings {
            for (on, pages) in daily_gains(reading.length, reading.finish(), &reading.entries) {
                match on {
                    Some(on) => dated.push(Gain { on, pages }),
                    None => undated += pages,
                }
            }
        }
        dated.sort_by_key(|gain| gain.on);
        Self { dated, undated }
    }

    /// Those of `period`; an unknown date is in all time only. A period is cut
    /// out of the gains, never out of the entries, since each gain depends on
    /// the ones before it.
    pub(super) fn within(mut self, period: Period) -> Self {
        self.dated.retain(|gain| period.holds(gain.on));
        if !period.holds_ended(None) {
            self.undated = 0;
        }
        self
    }

    /// The gains of a known day, oldest first.
    pub(super) fn dated(&self) -> &[Gain] {
        &self.dated
    }

    pub(super) fn total(&self) -> i64 {
        self.dated.iter().map(|gain| gain.pages).sum::<i64>() + self.undated
    }
}

/// How many pages into the book a position is. `None` while the page count or
/// the unit's own Length is unknown.
fn point(unit: ProgressUnit, position: i32, length: Length) -> Option<i64> {
    let pages = i64::from(length.page_count?);
    unit.done_out_of(position, unit.of_length(length), pages)
}

/// Each entry gains what it goes past the furthest point so far, and a finish
/// gains the rest of the book, on no day if its date is unknown. Without a page
/// count there is nothing to gain.
fn daily_gains(
    length: Length,
    finish: Option<Finish>,
    entries: &[Entry],
) -> BTreeMap<Option<Date>, i64> {
    let Some(page_count) = length.page_count.map(i64::from) else {
        return BTreeMap::new();
    };
    let points = entries
        .iter()
        .filter_map(|e| Some((Some(e.on), point(e.unit, e.position, length)?)));
    let finish = finish.map(|finish| (finish.on, page_count));

    past_furthest(points.chain(finish))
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
        daily_gains(length, finished.map(|on| Finish { on: Some(on) }), entries)
            .into_iter()
            .filter_map(|(on, pages)| Some((on?, pages)))
            .collect()
    }

    #[test]
    fn a_finish_on_an_unknown_date_gains_the_rest_on_no_day() {
        let entries = pages(&[(30, FIRST)]);
        let read = daily_gains(LENGTH, Some(Finish { on: None }), &entries);
        assert_eq!(read, BTreeMap::from([(Some(FIRST), 30), (None, 70)]));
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
