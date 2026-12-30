//! Stats, Reading goals, Streak and Badges. Only the Reading goal is stored:
//! everything else is computed on demand from the owner's history. Nothing
//! depends on this module.

pub(crate) mod badges;
pub(crate) mod finished;
pub(crate) mod goals;
pub(crate) mod library;
mod loans_given;
mod own_units;
mod pages;
mod streak;

use serde::Deserialize;
use sqlx::PgPool;
use time::{Date, Month};

use crate::{
    error::ApiError,
    ids::{LibraryId, UserId},
    libraries,
};

/// The calendar year asked for, if it is one a goal or stats can have. It is
/// read wider than `i32` so that a huge one is refused here too.
fn check_year(year: i64) -> Result<i32, ApiError> {
    i32::try_from(year)
        .ok()
        .filter(|year| (1..=9999).contains(year))
        .ok_or_else(|| ApiError::Validation("year must be between 1 and 9999".into()))
}

#[derive(Deserialize)]
pub(crate) struct StatsQuery {
    year: Option<i64>,
}

/// The dates stats are asked for: one calendar year, or all of them.
#[derive(Clone, Copy)]
struct Period {
    year: Option<i32>,
    from: Option<Date>,
    to: Option<Date>,
}

impl Period {
    fn holds(&self, day: Date) -> bool {
        self.from.is_none_or(|from| from <= day) && self.to.is_none_or(|to| day <= to)
    }

    /// A Reading that ended on an unknown date is in all time only.
    fn holds_ended(&self, day: Option<Date>) -> bool {
        day.map_or(self.year.is_none(), |day| self.holds(day))
    }

    fn of(asked: Option<i64>) -> Result<Self, ApiError> {
        let Some(asked) = asked else {
            return Ok(Self {
                year: None,
                from: None,
                to: None,
            });
        };
        let year = check_year(asked)?;
        let day = |month, day| {
            Date::from_calendar_date(year, month, day).map_err(|e| ApiError::Internal(e.into()))
        };
        Ok(Self {
            year: Some(year),
            from: Some(day(Month::January, 1)?),
            to: Some(day(Month::December, 31)?),
        })
    }
}

/// Whose history is asked for.
#[derive(Debug, Clone, Copy)]
struct Subject {
    owner: UserId,
}

impl Subject {
    fn own(user: UserId) -> Self {
        Self { owner: user }
    }

    /// The owner of a Library; the usual 404 otherwise.
    async fn of_library(db: &PgPool, viewer: UserId, id: LibraryId) -> Result<Self, ApiError> {
        let library = libraries::read_one(db, viewer, id).await?;
        Ok(Self {
            owner: library.owner_id(),
        })
    }
}
