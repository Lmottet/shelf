//! What a User has read, over all their Library Items: the Readings that
//! ended, the days with reading activity, and each Reading's Progress entries.
//! What counts as a finish or an activity day is decided here; what is made of
//! it (totals, goals, Badges, the Streak) is `stats`'.
//!
//! Dates after today are included: callers cut their own period. It never
//! calls `items`.

use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

use crate::{
    editions::{Format, Length},
    ids::UserId,
    items::Outcome,
    progress::ProgressUnit,
};

/// A Reading that was finished or abandoned.
pub(crate) struct Ended {
    pub(crate) on: Date,
    pub(crate) outcome: Outcome,
    /// The Reading's id.
    pub(crate) reading: Uuid,
    /// The Library Item read.
    pub(crate) item: Uuid,
    /// The item's, as it is now.
    pub(crate) rating: Option<i16>,
    /// The item's Edition.
    pub(crate) edition: Uuid,
    /// The Edition's, as it is now, and so is `page_count`.
    pub(crate) format: Format,
    pub(crate) page_count: Option<i32>,
}

/// `owner`'s ended Readings, by the day they ended, then in the order they were
/// recorded.
pub(crate) async fn ended(db: &PgPool, owner: UserId) -> Result<Vec<Ended>, sqlx::Error> {
    sqlx::query_as!(
        Ended,
        r#"SELECT r.finished_on AS "on!: Date",
                  r.outcome AS "outcome!: Outcome",
                  r.id AS reading,
                  i.id AS item,
                  i.rating,
                  e.id AS edition,
                  e.format AS "format: Format",
                  e.page_count
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           JOIN editions e ON e.id = i.edition_id
           WHERE i.user_id = $1 AND r.finished_on IS NOT NULL
           ORDER BY r.finished_on, r.created_at, r.id"#,
        owner.get(),
    )
    .fetch_all(db)
    .await
}

/// `owner`'s activity days, ascending and each once: a Progress entry's date,
/// and a Reading's start and finish dates, whatever its outcome.
pub(crate) async fn activity_days(db: &PgPool, owner: UserId) -> Result<Vec<Date>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT d.day AS "day!"
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           CROSS JOIN LATERAL (
               VALUES (r.started_on), (r.finished_on)
               UNION ALL
               SELECT p.logged_on FROM progress_entries p WHERE p.reading_id = r.id
           ) AS d (day)
           WHERE i.user_id = $1 AND d.day IS NOT NULL
           GROUP BY d.day
           ORDER BY d.day"#,
        owner.get(),
    )
    .fetch_all(db)
    .await
}

/// One Progress entry of a logged Reading.
pub(crate) struct Entry {
    pub(crate) unit: ProgressUnit,
    pub(crate) position: i32,
    pub(crate) on: Date,
}

/// A Reading with everything logged on it.
pub(crate) struct ReadingEntries {
    pub(crate) id: Uuid,
    /// The Edition's, as it is now.
    pub(crate) length: Length,
    /// Set only when the outcome is finished.
    pub(crate) finished_on: Option<Date>,
    /// By day, then in the order they were logged.
    pub(crate) entries: Vec<Entry>,
}

/// Every Reading of `owner`'s with its Progress entries, ended or not.
pub(crate) async fn logged(db: &PgPool, owner: UserId) -> Result<Vec<ReadingEntries>, sqlx::Error> {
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

    let mut readings: Vec<ReadingEntries> = Vec::new();
    for row in rows {
        if readings.last().is_none_or(|r| r.id != row.id) {
            readings.push(ReadingEntries {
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
    Ok(readings)
}
