//! Which days a Reading allows: the one place that says it, for the dates given
//! to a Reading (`readings`) and for those of what is logged on it
//! (`progress`). Pure.
//!
//! A start or a finish still to come is accepted: a date typed wrong is put
//! right by typing it again. Nothing logged is dated after today, whatever the
//! Reading says.

use time::Date;

use crate::{
    day::Day,
    error::{ApiError, ProblemCode},
};

/// The days of one Reading. Either end may be unknown.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Span {
    pub(crate) started_on: Option<Day>,
    pub(crate) finished_on: Option<Day>,
}

impl Span {
    /// These two dates, unless the finish is before the start.
    pub(crate) fn of(started_on: Option<Day>, finished_on: Option<Day>) -> Result<Self, ApiError> {
        if let (Some(start), Some(finish)) = (started_on, finished_on)
            && finish < start
        {
            return Err(ApiError::Validation(
                "finished_on cannot be before started_on".into(),
            ));
        }
        Ok(Self {
            started_on,
            finished_on,
        })
    }

    /// The last day something can be logged on.
    fn latest(self, today: Date) -> Date {
        self.finished_on.map_or(today, |Day(end)| end.min(today))
    }

    /// `on`, moved within the Reading and not after `today`, which wins over a
    /// start still to come. For what must be logged whatever its day.
    pub(crate) fn hold(self, on: Day, today: Date) -> Day {
        let on = self.started_on.map_or(on.0, |Day(start)| on.0.max(start));
        Day(on.min(self.latest(today)))
    }

    /// `on`, if it is within the Reading and not after `today`.
    pub(crate) fn require(self, on: Date, today: Date) -> Result<Day, ApiError> {
        let refused = |detail: String| ApiError::Refused {
            code: ProblemCode::EntryDateOutOfRange,
            detail: detail.into(),
        };
        if let Some(Day(start)) = self.started_on
            && on < start
        {
            return Err(refused(format!("on must be {start} or later")));
        }
        let latest = self.latest(today);
        if on > latest {
            return Err(refused(format!("on must be {latest} or earlier")));
        }
        Ok(Day(on))
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    const TODAY: Date = date!(2026 - 03 - 10);

    fn span(started: Option<Date>, finished: Option<Date>) -> Span {
        Span::of(started.map(Day), finished.map(Day)).unwrap()
    }

    #[test]
    fn a_finish_is_not_before_the_start() {
        let day = |d| Some(Day(d));
        assert!(Span::of(day(date!(2026 - 03 - 02)), day(date!(2026 - 03 - 01))).is_err());
        assert!(Span::of(day(date!(2027 - 01 - 01)), None).is_ok());
    }

    #[test]
    fn a_day_is_held_within_the_reading_and_not_after_today() {
        let read = span(Some(date!(2026 - 01 - 05)), Some(date!(2026 - 02 - 05)));
        for (on, held) in [
            (date!(2026 - 01 - 01), date!(2026 - 01 - 05)),
            (date!(2026 - 01 - 20), date!(2026 - 01 - 20)),
            (date!(2026 - 03 - 01), date!(2026 - 02 - 05)),
        ] {
            assert_eq!(read.hold(Day(on), TODAY), Day(held));
        }
        let later = span(Some(date!(2027 - 01 - 05)), Some(date!(2027 - 01 - 10)));
        assert_eq!(later.hold(Day(date!(2026 - 03 - 09)), TODAY), Day(TODAY));
    }

    #[test]
    fn a_day_outside_is_refused() {
        let open = span(Some(date!(2026 - 01 - 05)), None);
        assert!(open.require(TODAY, TODAY).is_ok());
        assert!(open.require(date!(2026 - 01 - 04), TODAY).is_err());
        assert!(open.require(date!(2026 - 03 - 11), TODAY).is_err());
    }
}
