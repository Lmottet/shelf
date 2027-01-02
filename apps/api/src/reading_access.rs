//! The owner's Reading, for everything that hangs off one. Another User's
//! Reading is the usual 404. It sits below `progress` and `sittings`, which both ask.

use sqlx::{PgConnection, PgExecutor};

use crate::{
    day::Day,
    editions::{Format, Length},
    error::ApiError,
    ids::{LibraryItemId, ReadingId, UserId},
    reading_days::Span,
};

/// The owner's Reading, as what is written under it is checked against.
pub(crate) struct OwnReading {
    /// Whether it has an outcome, on a known date or not.
    pub(crate) ended: bool,
    pub(crate) days: Span,
    /// The Edition's, as it is now, and so is `length`.
    pub(crate) format: Format,
    pub(crate) length: Length,
}

/// The owner named in the WHERE clause, with `$lock` at the end.
macro_rules! own_reading_query {
    ($lock:tt, $owner:expr, $item:expr, $reading:expr) => {
        sqlx::query!(
            r#"SELECT r.outcome IS NOT NULL AS "ended!",
                      r.started_on AS "started_on: Day",
                      r.finished_on AS "finished_on: Day",
                      e.format AS "format: Format",
                      e.page_count, e.chapter_count, e.duration_minutes
               FROM readings r
               JOIN library_items i ON i.id = r.library_item_id
               JOIN editions e ON e.id = i.edition_id
               WHERE r.id = $1 AND i.id = $2 AND i.user_id = $3 "#
                + $lock,
            $reading.get(),
            $item.get(),
            $owner.get()
        )
        .map(|row| OwnReading {
            ended: row.ended,
            days: Span {
                started_on: row.started_on,
                finished_on: row.finished_on,
            },
            format: row.format,
            length: Length {
                page_count: row.page_count,
                chapter_count: row.chapter_count,
                duration_minutes: row.duration_minutes,
            },
        })
    };
}

/// The owner's Reading, for a read.
pub(crate) async fn own(
    db: impl PgExecutor<'_>,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
) -> Result<OwnReading, ApiError> {
    own_reading_query!("", owner, item, reading)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}

/// Holds the owner's item until the transaction ends, which every write of a
/// Reading does before it touches one: a Reading says something about its
/// item, and removing an item takes the item, then its Readings. Another
/// User's item is the usual 404.
pub(crate) async fn hold_item(
    conn: &mut PgConnection,
    owner: UserId,
    item: LibraryItemId,
) -> Result<(), ApiError> {
    sqlx::query!(
        "SELECT id FROM library_items WHERE id = $1 AND user_id = $2 FOR NO KEY UPDATE",
        item.get(),
        owner.get()
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(())
}

/// The owner's Reading, locked until the caller's transaction ends: the writes
/// under it take their turn, and a finish cannot slip in between the check and
/// the write.
pub(crate) async fn lock_own(
    conn: &mut PgConnection,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
) -> Result<OwnReading, ApiError> {
    own_reading_query!("FOR UPDATE OF r", owner, item, reading)
        .fetch_optional(conn)
        .await?
        .ok_or(ApiError::NotFound)
}
