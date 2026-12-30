//! What a User has read, over all their Library Items, read once: every
//! Reading with its Progress entries, and the days of the ended Sittings; from that the Readings that ended and
//! the days with reading activity.
//! What counts as a finish or an activity day is decided here; what is made of
//! it (totals, goals, Badges, the Streak) is `stats`'.
//!
//! Dates after today are included: callers cut their own period. It never
//! calls `items`.

use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

use crate::{
    clock,
    editions::{Format, Length},
    ids::UserId,
    items::Outcome,
    progress::ProgressUnit,
};

/// A Reading that was finished or abandoned.
pub(crate) struct Ended {
    /// Null when the date is unknown.
    pub(crate) on: Option<Date>,
    pub(crate) outcome: Outcome,
    /// The Reading's id.
    pub(crate) reading: Uuid,
    /// The Library Item read.
    pub(crate) item: Uuid,
    /// The item's, as it is now.
    pub(crate) rating: Option<i16>,
    /// The item's Edition.
    pub(crate) edition: Uuid,
    /// The Edition's, as it is now, and so is `length`.
    pub(crate) format: Format,
    pub(crate) length: Length,
}

/// One Progress entry of a Reading.
pub(crate) struct Entry {
    pub(crate) unit: ProgressUnit,
    pub(crate) position: i32,
    pub(crate) on: Date,
}

/// A Reading with everything logged on it.
pub(crate) struct Reading {
    id: Uuid,
    item: Uuid,
    rating: Option<i16>,
    edition: Uuid,
    /// The Edition's, as it is now, and so is `length`.
    pub(crate) format: Format,
    pub(crate) length: Length,
    started_on: Option<Date>,
    finished_on: Option<Date>,
    /// Null exactly while the Reading is in progress.
    outcome: Option<Outcome>,
    /// By day, then in the order they were logged.
    pub(crate) entries: Vec<Entry>,
}

impl Reading {
    /// The day it was finished; `None` when open, abandoned, or finished on
    /// an unknown date.
    pub(crate) fn finished(&self) -> Option<Date> {
        self.finished_on
            .filter(|_| self.outcome == Some(Outcome::Finished))
    }

    pub(crate) fn finished_on_unknown_date(&self) -> bool {
        self.outcome == Some(Outcome::Finished) && self.finished_on.is_none()
    }
}

/// Every Reading of one User, ended or not. The ended ones come as those with
/// no date, then by the day they ended, each in the order they were recorded.
pub(crate) struct History {
    pub(crate) readings: Vec<Reading>,
    /// The day each ended Sitting started, in Europe/Paris.
    sat_on: Vec<Date>,
}

impl History {
    /// The finished and abandoned Readings, in the order of `readings`.
    pub(crate) fn ended(&self) -> impl DoubleEndedIterator<Item = Ended> {
        self.readings.iter().filter_map(|r| {
            Some(Ended {
                on: r.finished_on,
                outcome: r.outcome?,
                reading: r.id,
                item: r.item,
                rating: r.rating,
                edition: r.edition,
                format: r.format,
                length: r.length,
            })
        })
    }

    /// The activity days, ascending and each once: a Progress entry's date,
    /// the day a Sitting started, and a Reading's start and finish dates,
    /// whatever its outcome.
    pub(crate) fn activity_days(&self) -> Vec<Date> {
        let mut days: Vec<Date> = self
            .readings
            .iter()
            .flat_map(|r| {
                let logged = r.entries.iter().map(|entry| entry.on);
                r.started_on.into_iter().chain(r.finished_on).chain(logged)
            })
            .chain(self.sat_on.iter().copied())
            .collect();
        days.sort_unstable();
        days.dedup();
        days
    }
}

/// `owner`'s reading history.
pub(crate) async fn of(db: &PgPool, owner: UserId) -> Result<History, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT r.id,
                  i.id AS item,
                  i.rating,
                  e.id AS edition,
                  e.format AS "format: Format",
                  e.page_count, e.chapter_count, e.duration_minutes,
                  r.started_on AS "started_on: Date",
                  r.finished_on AS "finished_on: Date",
                  r.outcome AS "outcome: Outcome",
                  p.unit AS "unit?: ProgressUnit",
                  p.position AS "position?",
                  p.logged_on AS "logged_on?: Date"
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           JOIN editions e ON e.id = i.edition_id
           LEFT JOIN progress_entries p ON p.reading_id = r.id
           WHERE i.user_id = $1
           ORDER BY r.finished_on NULLS FIRST, r.created_at, r.id, p.logged_on, p.created_at, p.id"#,
        owner.get(),
    )
    .fetch_all(db)
    .await?;

    let mut readings: Vec<Reading> = Vec::new();
    for row in rows {
        if readings.last().is_none_or(|r| r.id != row.id) {
            readings.push(Reading {
                id: row.id,
                item: row.item,
                rating: row.rating,
                edition: row.edition,
                format: row.format,
                length: Length {
                    page_count: row.page_count,
                    chapter_count: row.chapter_count,
                    duration_minutes: row.duration_minutes,
                },
                started_on: row.started_on,
                finished_on: row.finished_on,
                outcome: row.outcome,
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
    // Apart from the query above: joined there, they would repeat each entry.
    // A running one is not counted: others would see the owner reading now.
    let sat_on = sqlx::query_scalar!(
        "SELECT started_at FROM sittings WHERE user_id = $1 AND ended_at IS NOT NULL",
        owner.get(),
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|at| clock::in_paris(at).date())
    .collect();
    Ok(History { readings, sat_on })
}
