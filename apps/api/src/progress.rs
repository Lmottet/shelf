//! Progress entries: where the owner of a Reading stands on a given day. The
//! latest one (newest day, then last created) is the Reading's current
//! position. No entry write changes the Reading or its status.
//!
//! The unit follows the Edition's Format when the entry is written and stays
//! with it, so a later Format correction rewrites no history: bounds and
//! percentage follow the entry's unit, each against its own Length.
//!
//! Every User reads the entries of every Library (ADR 0014) through
//! [`list_library_item_entries`].

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    clock::Clock,
    day::Day,
    editions::{ChapterCount, DurationMinutes, Format, Length, PageCount},
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Patch, Path},
    ids::{LibraryId, LibraryItemId, ProgressEntryId, ReadingId, UserId},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ProgressUnit {
    /// The page reached, in a physical book.
    Page,
    /// The chapter being read, in an ebook.
    Chapter,
    /// The minutes left to listen at 1x speed, in an audiobook.
    RemainingMinutes,
}

impl ProgressUnit {
    pub(crate) fn of(format: Format) -> Self {
        match format {
            Format::Physical => Self::Page,
            Format::Ebook => Self::Chapter,
            Format::Audio => Self::RemainingMinutes,
        }
    }

    /// The lowest position, and the highest while the Length is unknown.
    fn range(self) -> (i32, i32) {
        match self {
            Self::Page => (0, PageCount::MAX),
            Self::Chapter => (1, ChapterCount::MAX),
            Self::RemainingMinutes => (0, DurationMinutes::MAX),
        }
    }

    /// How far done a position is, out of `scale`, in exact integer arithmetic,
    /// rounded down and held within 0 to `scale`. `length` is this unit's own
    /// ([`Self::of_length`]); `None` while it is unknown.
    pub(crate) fn done_out_of(self, position: i32, length: Option<i32>, scale: i64) -> Option<i64> {
        let length = i64::from(length.filter(|l| *l > 0)?);
        let position = i64::from(position);
        let done = match self {
            Self::Page => position,
            // The chapter being read is not finished.
            Self::Chapter => position - 1,
            Self::RemainingMinutes => length - position,
        };
        Some((done * scale / length).clamp(0, scale))
    }

    /// The part of `length` this unit is counted against.
    pub(crate) fn of_length(self, length: Length) -> Option<i32> {
        match self {
            Self::Page => length.page_count,
            Self::Chapter => length.chapter_count,
            Self::RemainingMinutes => length.duration_minutes,
        }
    }
}

/// How far into `length` a position is, rounded down and held within 0 to 100:
/// a Length corrected below an entry would leave that range.
fn percent(unit: ProgressUnit, position: i32, length: Option<i32>) -> Option<i32> {
    i32::try_from(unit.done_out_of(position, length, 100)?).ok()
}

/// The current position of a Reading.
#[derive(Serialize, ToSchema)]
pub(crate) struct Progress {
    unit: ProgressUnit,
    position: i32,
    /// The day it was logged for, `YYYY-MM-DD`.
    #[schema(value_type = String, format = Date)]
    on: Day,
    /// 0 to 100, rounded down; null when the Edition's Length is unknown.
    percent: Option<i32>,
}

/// Where someone stands in a book, without the day they logged it.
#[derive(Serialize, ToSchema)]
pub(crate) struct ReadingPosition {
    unit: ProgressUnit,
    position: i32,
    /// 0 to 100, rounded down; null when the Edition's Length is unknown.
    percent: Option<i32>,
}

impl Progress {
    /// The position, if it was logged in `unit`.
    pub(crate) fn position_in(&self, unit: ProgressUnit) -> Option<i32> {
        (self.unit == unit).then_some(self.position)
    }
}

impl From<Progress> for ReadingPosition {
    fn from(progress: Progress) -> Self {
        Self {
            unit: progress.unit,
            position: progress.position,
            percent: progress.percent,
        }
    }
}

/// One Progress entry of a Reading.
#[derive(Serialize, ToSchema)]
pub(crate) struct ProgressEntry {
    id: Uuid,
    unit: ProgressUnit,
    position: i32,
    /// The day it was logged for, `YYYY-MM-DD`.
    #[schema(value_type = String, format = Date)]
    on: Day,
    /// 0 to 100, rounded down; null when the Edition's Length is unknown.
    percent: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// A Progress entry as its table holds it.
struct EntryRow {
    id: Uuid,
    unit: ProgressUnit,
    position: i32,
    logged_on: Day,
    created_at: OffsetDateTime,
}

impl EntryRow {
    fn answer(self, length: Length) -> ProgressEntry {
        ProgressEntry {
            id: self.id,
            unit: self.unit,
            position: self.position,
            on: self.logged_on,
            percent: percent(self.unit, self.position, self.unit.of_length(length)),
            created_at: self.created_at,
        }
    }
}

/// The current position of each of these Readings that has one. Whose they are
/// is the caller's call.
pub(crate) async fn of_readings(
    db: impl sqlx::PgExecutor<'_>,
    readings: &[Uuid],
) -> Result<HashMap<Uuid, Progress>, ApiError> {
    // The order of the entry list, so its first entry is always this one.
    let rows = sqlx::query!(
        r#"SELECT DISTINCT ON (p.reading_id)
                  p.reading_id, p.unit AS "unit: ProgressUnit", p.position,
                  p.logged_on AS "logged_on: Day",
                  e.page_count, e.chapter_count, e.duration_minutes
           FROM progress_entries p
           JOIN readings r ON r.id = p.reading_id
           JOIN library_items i ON i.id = r.library_item_id
           JOIN editions e ON e.id = i.edition_id
           WHERE p.reading_id = ANY($1)
           ORDER BY p.reading_id, p.logged_on DESC, p.created_at DESC, p.id DESC"#,
        readings
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let length = Length {
                page_count: row.page_count,
                chapter_count: row.chapter_count,
                duration_minutes: row.duration_minutes,
            };
            let progress = Progress {
                unit: row.unit,
                position: row.position,
                on: row.logged_on,
                percent: percent(row.unit, row.position, row.unit.of_length(length)),
            };
            (row.reading_id, progress)
        })
        .collect())
}

/// The last day each of these items' open Readings were started or logged on,
/// for those with any such day. Whose they are is the caller's call.
pub(crate) async fn last_days(
    db: impl sqlx::PgExecutor<'_>,
    items: &[Uuid],
) -> Result<HashMap<Uuid, Day>, ApiError> {
    // Open is "no outcome"; GREATEST and MAX pass over the unknown days.
    let rows = sqlx::query!(
        r#"SELECT r.library_item_id,
                  MAX(GREATEST(r.started_on, p.logged_on)) AS "day: Day"
           FROM readings r
           LEFT JOIN progress_entries p ON p.reading_id = r.id
           WHERE r.library_item_id = ANY($1) AND r.outcome IS NULL
           GROUP BY r.library_item_id"#,
        items
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| Some((row.library_item_id, row.day?)))
        .collect())
}

/// What an entry of one of the owner's Readings is checked against.
struct OwnReading {
    /// Whether it has an outcome, on a known date or not.
    ended: bool,
    started_on: Option<Day>,
    finished_on: Option<Day>,
    format: Format,
    length: Length,
}

impl OwnReading {
    /// `position`, if it fits this unit; only the cap bounds it while the
    /// Length is unknown.
    fn position(&self, unit: ProgressUnit, position: i64) -> Result<i32, ApiError> {
        let (lowest, cap) = unit.range();
        let highest = unit.of_length(self.length).unwrap_or(cap);
        i32::try_from(position)
            .ok()
            .filter(|p| (lowest..=highest).contains(p))
            .ok_or_else(|| ApiError::Refused {
                code: ProblemCode::ProgressOutOfBounds,
                detail: format!("position must be from {lowest} to {highest}").into(),
            })
    }

    /// `position` as an open Reading takes it, with its unit.
    fn open_at(&self, position: i64) -> Result<(ProgressUnit, i32), ApiError> {
        if self.ended {
            return Err(ApiError::ReadingClosed);
        }
        let unit = ProgressUnit::of(self.format);
        Ok((unit, self.position(unit, position)?))
    }

    /// `on`, moved within the Reading and not after `today`, which wins over
    /// a start still to come.
    fn held_date(&self, on: Day, today: Date) -> Day {
        let latest = self.finished_on.map_or(today, |Day(end)| end.min(today));
        let on = self.started_on.map_or(on.0, |Day(start)| on.0.max(start));
        Day(on.min(latest))
    }

    /// `on`, if it is within the Reading and not after `today`.
    fn date(&self, on: Date, today: Date) -> Result<Day, ApiError> {
        if let Some(Day(start)) = self.started_on
            && on < start
        {
            return Err(ApiError::Refused {
                code: ProblemCode::EntryDateOutOfRange,
                detail: format!("on must be {start} or later").into(),
            });
        }
        let latest = self.finished_on.map_or(today, |Day(end)| end.min(today));
        if on > latest {
            return Err(ApiError::Refused {
                code: ProblemCode::EntryDateOutOfRange,
                detail: format!("on must be {latest} or earlier").into(),
            });
        }
        Ok(Day(on))
    }
}

/// The [`OwnReading`] query, the owner named in the WHERE clause, with
/// `$lock` at the end.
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
            started_on: row.started_on,
            finished_on: row.finished_on,
            format: row.format,
            length: Length {
                page_count: row.page_count,
                chapter_count: row.chapter_count,
                duration_minutes: row.duration_minutes,
            },
        })
    };
}

/// `query_as!(EntryRow, ..)` with the columns filled in between `$before` and
/// `$after`. The table is always called `p`.
macro_rules! entry_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            EntryRow,
            $before
                + r#" p.id, p.unit AS "unit: ProgressUnit", p.position,
                      p.logged_on AS "logged_on: Day", p.created_at "#
                + $after,
            $($arg),*
        )
    };
}

/// The owner's Reading, locked until the caller's transaction ends: entry
/// writes take their turn, and a finish cannot slip in between the check and
/// the write. 404 for anyone else's, or a Reading not on that item.
async fn lock_own_reading(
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

/// Log `position` on the owner's open Reading, inside the caller's
/// transaction, so it sees what that transaction has already written (a
/// Reading just started, a Length just filled). `on` defaults to today.
pub(crate) async fn add(
    conn: &mut PgConnection,
    clock: &Clock,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
    position: i64,
    on: Option<Day>,
) -> Result<ProgressEntry, ApiError> {
    let target = lock_own_reading(conn, owner, item, reading).await?;
    let (unit, position) = target.open_at(position)?;
    let today = clock.today_in_paris();
    let on = target.date(on.map_or(today, |d| d.0), today)?;
    let id = ProgressEntryId::new();
    let row = insert(conn, id, reading, unit, position, on, clock.now()).await?;
    Ok(row.answer(target.length))
}

async fn insert(
    conn: &mut PgConnection,
    id: ProgressEntryId,
    reading: ReadingId,
    unit: ProgressUnit,
    position: i32,
    on: Day,
    now: OffsetDateTime,
) -> Result<EntryRow, sqlx::Error> {
    entry_query!(
        "INSERT INTO progress_entries AS p
             (id, reading_id, unit, position, logged_on, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)
         RETURNING",
        "",
        id.get(),
        reading.get(),
        unit as ProgressUnit,
        position,
        on as Day,
        now,
    )
    .fetch_one(conn)
    .await
}

/// [`add`] for what happened on `on`, held within the Reading and not after
/// today, so that a date corrected since never keeps a timer from stopping.
pub(crate) async fn add_on_or_after_start(
    conn: &mut PgConnection,
    clock: &Clock,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
    position: i64,
    on: Day,
) -> Result<ProgressEntryId, ApiError> {
    let target = lock_own_reading(conn, owner, item, reading).await?;
    let on = target.held_date(on, clock.today_in_paris());
    let (unit, position) = target.open_at(position)?;
    let id = ProgressEntryId::new();
    insert(conn, id, reading, unit, position, on, clock.now()).await?;
    Ok(id)
}

/// Log the end of the book on a Reading of the owner's that was just finished,
/// dated `on` held within the Reading and not after today. Answers the entry
/// that says so, the one already there if the Reading stood at its end, or
/// nothing while the Length that says where that is stays unknown. An entry
/// added here goes again with [`remove_finish_entries`].
pub(crate) async fn add_at_end(
    conn: &mut PgConnection,
    clock: &Clock,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
    on: Day,
) -> Result<Option<ProgressEntryId>, ApiError> {
    let target = lock_own_reading(conn, owner, item, reading).await?;
    let unit = ProgressUnit::of(target.format);
    let end = match unit {
        ProgressUnit::RemainingMinutes => Some(0),
        _ => unit.of_length(target.length),
    };
    let Some(position) = end else {
        return Ok(None);
    };
    let held = of_readings(&mut *conn, &[reading.get()])
        .await?
        .remove(&reading.get())
        .and_then(|held| held.position_in(unit));
    if held == Some(position) {
        let latest = sqlx::query_scalar!(
            "SELECT id FROM progress_entries WHERE reading_id = $1
             ORDER BY logged_on DESC, created_at DESC, id DESC LIMIT 1",
            reading.get()
        )
        .fetch_one(conn)
        .await?;
        return Ok(Some(ProgressEntryId::from(latest)));
    }
    let on = target.held_date(on, clock.today_in_paris());
    let id = ProgressEntryId::new();
    insert(conn, id, reading, unit, position, on, clock.now()).await?;
    sqlx::query!(
        "INSERT INTO finish_entries (entry_id) VALUES ($1)",
        id.get()
    )
    .execute(conn)
    .await?;
    Ok(Some(id))
}

/// Date the entries that finishing a Reading added by itself `on`, or today if
/// that is earlier. Whose it is is the caller's call.
pub(crate) async fn move_finish_entries(
    conn: &mut PgConnection,
    clock: &Clock,
    reading: ReadingId,
    on: Day,
) -> Result<(), sqlx::Error> {
    let on = Day(on.0.min(clock.today_in_paris()));
    sqlx::query!(
        "UPDATE progress_entries p SET logged_on = $2, updated_at = $3
         FROM finish_entries f
         WHERE p.id = f.entry_id AND p.reading_id = $1",
        reading.get(),
        on as Day,
        clock.now()
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Remove the entries that finishing a Reading added by itself. Whose it is is
/// the caller's call.
pub(crate) async fn remove_finish_entries(
    conn: &mut PgConnection,
    reading: ReadingId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM progress_entries p USING finish_entries f
         WHERE p.id = f.entry_id AND p.reading_id = $1",
        reading.get()
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// List the Progress entries of one of your Readings.
///
/// Newest day first, then the last created: the first is the Reading's current
/// position. Another User's item, or a Reading that is not on that item, is a
/// 404.
#[utoipa::path(
    get,
    operation_id = "list_progress_entries",
    path = "/me/library/items/{id}/readings/{reading_id}/progress",
    tag = "progress",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 200, description = "The Reading's entries", body = Vec<ProgressEntry>),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
) -> Result<Json<Vec<ProgressEntry>>, ApiError> {
    let target = own_reading_query!("", user.id, item, reading)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let rows = entry_query!(
        "SELECT",
        "FROM progress_entries p
         JOIN readings r ON r.id = p.reading_id
         JOIN library_items i ON i.id = r.library_item_id
         WHERE p.reading_id = $1 AND i.user_id = $2
         ORDER BY p.logged_on DESC, p.created_at DESC, p.id DESC",
        reading.get(),
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter().map(|r| r.answer(target.length)).collect(),
    ))
}

/// List the Progress entries of a Reading in any Library.
///
/// Newest day first, then the last created: the first is the Reading's current
/// position.
#[utoipa::path(
    get,
    operation_id = "list_library_item_progress_entries",
    path = "/libraries/{id}/items/{item_id}/readings/{reading_id}/progress",
    tag = "progress",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("item_id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 200, description = "The Reading's entries", body = Vec<ProgressEntry>),
        (status = 404, description = "No such Reading on that item in that Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_library_item_entries(
    _: AuthUser,
    State(state): State<AppState>,
    Path((library, item, reading)): Path<(LibraryId, LibraryItemId, ReadingId)>,
) -> Result<Json<Vec<ProgressEntry>>, ApiError> {
    let length = sqlx::query!(
        "SELECT e.page_count, e.chapter_count, e.duration_minutes
         FROM readings r
         JOIN library_items i ON i.id = r.library_item_id
         JOIN editions e ON e.id = i.edition_id
         WHERE r.id = $1 AND i.id = $2 AND i.library_id = $3",
        reading.get(),
        item.get(),
        library.get(),
    )
    .map(|row| Length {
        page_count: row.page_count,
        chapter_count: row.chapter_count,
        duration_minutes: row.duration_minutes,
    })
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let rows = entry_query!(
        "SELECT",
        "FROM progress_entries p
         WHERE p.reading_id = $1
         ORDER BY p.logged_on DESC, p.created_at DESC, p.id DESC",
        reading.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(|r| r.answer(length)).collect()))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewProgressEntry {
    /// In the unit of the Edition's Format: the page reached, the chapter being
    /// read, or the minutes left.
    #[schema(value_type = i32)]
    position: i64,
    /// `YYYY-MM-DD`; today in Europe/Paris when left out.
    #[schema(value_type = Option<String>, format = Date)]
    on: Option<Day>,
}

/// Log your progress in a Reading.
///
/// The unit follows the Edition's Format. A page runs from 0, a chapter from 1
/// and the remaining minutes from 0, up to the Edition's Length when it is
/// known. The date is not in the future, nor before the Reading's start. A
/// finished or abandoned Reading takes no new entry. Logging never starts or
/// finishes a Reading.
#[utoipa::path(
    post,
    operation_id = "add_progress_entry",
    path = "/me/library/items/{id}/readings/{reading_id}/progress",
    tag = "progress",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    request_body = NewProgressEntry,
    responses(
        (status = 201, description = "The new entry", body = ProgressEntry),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Reading is finished or abandoned (`reading_closed`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A position out of bounds (`progress_out_of_bounds`), a date out of range (`entry_date_out_of_range`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
    Json(input): Json<NewProgressEntry>,
) -> Result<(StatusCode, Json<ProgressEntry>), ApiError> {
    let mut tx = state.db.begin().await?;
    let entry = add(
        &mut tx,
        &state.clock,
        user.id,
        item,
        reading,
        input.position,
        input.on,
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(entry)))
}

/// A change to a Progress entry. Absent fields stay; neither can be cleared.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateProgressEntry {
    /// In the entry's own unit.
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    position: Patch<i64>,
    /// `YYYY-MM-DD`; when left out, the entry's date stays and is still checked.
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    on: Patch<Day>,
}

/// Edit one of your Progress entries.
///
/// Allowed on any Reading, finished ones included. The entry keeps its unit,
/// whatever the Edition's Format is now. The entry's date, sent or kept, is
/// checked against the Reading as it is now: not before its start, not after
/// its finish date nor today. A position is checked against the Edition's
/// Length only when sent, so one past a Length since corrected stays as logged.
#[utoipa::path(
    patch,
    operation_id = "update_progress_entry",
    path = "/me/library/items/{id}/readings/{reading_id}/progress/{entry_id}",
    tag = "progress",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("entry_id" = Uuid, Path, description = "Progress entry id"),
    ),
    request_body = UpdateProgressEntry,
    responses(
        (status = 200, description = "The updated entry", body = ProgressEntry),
        (status = 404, description = "No such entry of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A position out of bounds (`progress_out_of_bounds`), a date, sent or kept, out of range (`entry_date_out_of_range`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, entry)): Path<(LibraryItemId, ReadingId, ProgressEntryId)>,
    Json(input): Json<UpdateProgressEntry>,
) -> Result<Json<ProgressEntry>, ApiError> {
    let position = input.position.required("position")?;
    let on = input.on.required("on")?;
    let mut tx = state.db.begin().await?;
    let target = lock_own_reading(&mut tx, user.id, item, reading).await?;
    // Every entry write holds the Reading's lock, so this one stays put.
    let kept = entry_query!(
        "SELECT",
        "FROM progress_entries p
         JOIN readings r ON r.id = p.reading_id
         JOIN library_items i ON i.id = r.library_item_id
         WHERE p.id = $1 AND p.reading_id = $2 AND i.user_id = $3",
        entry.get(),
        reading.get(),
        user.id.get()
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let position = position
        .map(|p| target.position(kept.unit, p))
        .transpose()?;
    let today = state.clock.today_in_paris();
    let on = target.date(on.unwrap_or(kept.logged_on).0, today)?;
    let row = entry_query!(
        "UPDATE progress_entries p SET
             position = COALESCE($4, p.position),
             logged_on = $5,
             updated_at = $6
         FROM readings r
         JOIN library_items i ON i.id = r.library_item_id
         WHERE p.id = $1 AND p.reading_id = $2
           AND r.id = p.reading_id AND i.user_id = $3
         RETURNING",
        "",
        entry.get(),
        reading.get(),
        user.id.get(),
        position,
        on as Day,
        state.clock.now(),
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(row.answer(target.length)))
}

/// Remove one of your Progress entries.
///
/// Allowed on any Reading. Another User's item, or an entry that is not of that
/// Reading on that item, is a 404.
#[utoipa::path(
    delete,
    operation_id = "remove_progress_entry",
    path = "/me/library/items/{id}/readings/{reading_id}/progress/{entry_id}",
    tag = "progress",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("entry_id" = Uuid, Path, description = "Progress entry id"),
    ),
    responses(
        (status = 204, description = "The entry is removed"),
        (status = 404, description = "No such entry of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, entry)): Path<(LibraryItemId, ReadingId, ProgressEntryId)>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let done = sqlx::query!(
        "DELETE FROM progress_entries p USING readings r, library_items i
         WHERE p.id = $1 AND p.reading_id = $2 AND r.id = p.reading_id
           AND i.id = r.library_item_id AND i.user_id = $3",
        entry.get(),
        reading.get(),
        user.id.get()
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_follows_the_format() {
        assert_eq!(ProgressUnit::of(Format::Physical), ProgressUnit::Page);
        assert_eq!(ProgressUnit::of(Format::Ebook), ProgressUnit::Chapter);
        assert_eq!(
            ProgressUnit::of(Format::Audio),
            ProgressUnit::RemainingMinutes
        );
    }

    #[test]
    fn a_percentage_is_rounded_down_within_0_and_100() {
        use ProgressUnit::{Chapter, Page, RemainingMinutes};
        for (unit, position, length, want) in [
            (Page, 0, 300, 0),
            (Page, 299, 300, 99),
            (Page, 301, 300, 100),
            (Chapter, 1, 12, 0),
            (Chapter, 12, 12, 91),
            (Chapter, 20, 12, 100),
            (RemainingMinutes, 1, 3, 66),
            (RemainingMinutes, 0, 3, 100),
            (RemainingMinutes, 4, 3, 0),
        ] {
            assert_eq!(
                percent(unit, position, Some(length)),
                Some(want),
                "{unit:?} {position} of {length}"
            );
        }
        assert_eq!(percent(Page, 10, None), None);
    }
}
