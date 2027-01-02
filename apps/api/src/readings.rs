//! Readings: many passes through one Library Item, each with optional start
//! and finish dates and an outcome. Reading status is derived from the current
//! Reading: rank 1 in the `reading_rank` view, which the Readings list reads and
//! a trigger keeps on the Library Item with its status, so "current" has one definition: an open Reading
//! before any ended one, then the newest start or finish date, an ended one
//! with neither last.
//!
//! Outcome semantics: a Reading is in progress exactly when it has no outcome.
//! It ends as `finished` or `abandoned` (did not finish, DNF), on
//! `finished_on` or on an unknown date when that is null. For an abandoned
//! Reading the date is when the User stopped reading.
//!
//! Dates are `YYYY-MM-DD` strings on the wire. A Library Item's Readings are
//! listed to its owner alone (ADR 0018), so another User's item gives the same
//! 404 as a missing one.

pub(crate) mod history;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    day::Day,
    editions::{self, LengthChange},
    error::{ApiError, Problem},
    extract::{Json, Patch, Path},
    ids::{EditionId, LibraryItemId, ReadingId},
    items::{Outcome, require_own_item},
    progress::{self, Progress},
    reading_access,
    reading_days::Span,
    sittings,
    state::AppState,
};

/// One pass through a Library Item.
#[derive(Serialize, ToSchema)]
pub(crate) struct Reading {
    id: Uuid,
    /// The Library Item this Reading belongs to.
    library_item_id: Uuid,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null while in progress, and when the date the Reading
    /// ended is unknown.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// Null exactly while the Reading is in progress. For `abandoned`,
    /// `finished_on` is the date the User stopped reading (the DNF date).
    outcome: Option<Outcome>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Where the owner stands: the latest Progress entry, or null.
    progress: Option<Progress>,
}

/// A Reading as its table holds it. Only [`answer`] turns one into a
/// [`Reading`].
struct ReadingRow {
    id: Uuid,
    library_item_id: Uuid,
    started_on: Option<Day>,
    finished_on: Option<Day>,
    outcome: Option<Outcome>,
    created_at: OffsetDateTime,
}

/// These Readings with their current positions, read for all at once.
async fn answer(
    db: &mut sqlx::PgConnection,
    rows: Vec<ReadingRow>,
) -> Result<Vec<Reading>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut progress = progress::of_readings(db, &ids).await?;
    Ok(rows
        .into_iter()
        .map(|row| Reading {
            progress: progress.remove(&row.id),
            id: row.id,
            library_item_id: row.library_item_id,
            started_on: row.started_on,
            finished_on: row.finished_on,
            outcome: row.outcome,
            created_at: row.created_at,
        })
        .collect())
}

/// [`answer`] for one Reading.
async fn answer_one(db: &mut sqlx::PgConnection, row: ReadingRow) -> Result<Reading, ApiError> {
    answer(db, vec![row])
        .await?
        .pop()
        .ok_or_else(|| anyhow::anyhow!("one Reading in, none out").into())
}

/// `query_as!(ReadingRow, ..)` with the columns filled in between `$before` and
/// `$after`. The table is always called `r`.
macro_rules! reading_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            ReadingRow,
            $before
                + r#" r.id, r.library_item_id, r.started_on AS "started_on: Day",
                      r.finished_on AS "finished_on: Day",
                      r.outcome AS "outcome: Outcome", r.created_at "#
                + $after,
            $($arg),*
        )
    };
}

/// Whether a Reading is still going. An open one has no finish date, which is
/// why the date lives in the ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Open,
    /// On an unknown day when that is `None`.
    Ended(Outcome, Option<Day>),
}

impl Standing {
    /// A finish date ends the Reading, as finished unless said otherwise.
    /// Without one, the outcome alone says whether it ended.
    fn of(finished_on: Option<Day>, outcome: Option<Outcome>) -> Self {
        match outcome.or(finished_on.map(|_| Outcome::Finished)) {
            Some(outcome) => Self::Ended(outcome, finished_on),
            None => Self::Open,
        }
    }

    fn outcome(self) -> Option<Outcome> {
        match self {
            Self::Open => None,
            Self::Ended(outcome, _) => Some(outcome),
        }
    }

    fn finished_on(self) -> Option<Day> {
        match self {
            Self::Open => None,
            Self::Ended(_, on) => on,
        }
    }
}

/// A Reading's start and state after an edit of `was`.
fn edited(
    started_on: Option<Day>,
    was: Standing,
    change: UpdateReading,
) -> Result<(Span, Standing), ApiError> {
    let started = change.started_on.or(started_on);
    // Clearing the finish date resumes, unless an outcome comes with it.
    let resumes = matches!(change.finished_on, Patch::Clear);
    let finished = change.finished_on.or(was.finished_on());
    let outcome = match change.outcome {
        Patch::Set(outcome) => Some(outcome),
        _ if resumes => None,
        Patch::Clear => was.outcome().map(|_| Outcome::Finished),
        Patch::Keep => was.outcome(),
    };
    let days = Span::of(started, finished)?;
    Ok((days, Standing::of(finished, outcome)))
}

/// What an edit of a Reading sets off beyond its own row.
#[derive(Debug, PartialEq, Eq)]
enum Follows {
    Nothing,
    /// An open Reading ended: its timer stops and, if finished, the end of the
    /// book is logged.
    Ends(Outcome),
    /// It is no longer finished: what finishing it logged goes.
    Unfinishes,
    /// Still finished, on another day: what finishing it logged moves there,
    /// or goes if the day is now unknown.
    Redates(Option<Day>),
}

fn follows(before: Standing, after: Standing) -> Follows {
    use Outcome::Finished;
    match (before, after) {
        (Standing::Open, Standing::Ended(outcome, _)) => Follows::Ends(outcome),
        (Standing::Ended(Finished, was), Standing::Ended(Finished, is)) if was != is => {
            Follows::Redates(is)
        }
        (Standing::Ended(Finished, _), Standing::Ended(Finished, _)) => Follows::Nothing,
        (Standing::Ended(Finished, _), _) => Follows::Unfinishes,
        _ => Follows::Nothing,
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewReading {
    /// `YYYY-MM-DD`.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`. Leave out for a Reading in progress, or one that ended on
    /// an unknown date.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// Defaults to `finished` when `finished_on` is given. Without
    /// `finished_on`, it records a Reading that ended on an unknown date. Use
    /// `abandoned` for a did-not-finish.
    outcome: Option<Outcome>,
    /// Where you already are: logged as a first Progress entry dated today in
    /// Europe/Paris, in the unit of the Edition's Format, within the same
    /// bounds as `add_progress_entry`. Only for a Reading in progress.
    #[schema(value_type = Option<i32>)]
    position: Option<i64>,
    /// The Edition's missing Length, filled as by `fill_edition_length`: a
    /// field already set keeps its value.
    length: Option<LengthChange>,
}

/// Record a Reading on one of your Library Items.
///
/// Allowed on any item, Wishlist included. Without a finish date or an outcome
/// the Reading is in progress. Another User's item is a 404.
///
/// `length` is filled first and `position` checked against the result. A
/// refusal writes nothing, neither the Reading nor the Length.
#[utoipa::path(
    post,
    path = "/me/library/items/{id}/readings",
    tag = "readings",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewReading,
    responses(
        (status = 201, description = "The new Reading", body = Reading),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, finish before start, `position` on an ended Reading, a position out of bounds (`progress_out_of_bounds`), a `position` on a Reading that starts after today (`entry_date_out_of_range`), or a bad Length", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewReading>,
) -> Result<(StatusCode, Json<Reading>), ApiError> {
    Span::of(input.started_on, input.finished_on)?;
    let outcome = Standing::of(input.finished_on, input.outcome).outcome();
    if input.position.is_some() && outcome.is_some() {
        return Err(ApiError::Validation(
            "position cannot be given on an ended Reading: only one in progress has one".into(),
        ));
    }
    let now = state.clock.now();
    let id = ReadingId::new();
    let mut tx = state.db.begin().await?;
    reading_access::hold_item(&mut tx, user.id, item).await?;
    let reading = reading_query!(
        "INSERT INTO readings AS r
             (id, library_item_id, started_on, finished_on, outcome, created_at, updated_at)
         SELECT $1, i.id, $4, $5, $6, $7, $7
         FROM library_items i
         WHERE i.id = $2 AND i.user_id = $3
         RETURNING",
        "",
        id.get(),
        item.get(),
        user.id.get(),
        input.started_on as Option<Day>,
        input.finished_on as Option<Day>,
        outcome as Option<Outcome>,
        now,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    // The Length first: the position is checked against what is then stored.
    if let Some(length) = &input.length {
        let edition = sqlx::query_scalar!(
            "SELECT edition_id FROM library_items WHERE id = $1 AND user_id = $2",
            item.get(),
            user.id.get(),
        )
        .fetch_one(&mut *tx)
        .await?;
        editions::fill_length(&mut tx, EditionId::from(edition), length, now).await?;
    }
    if let Some(position) = input.position {
        progress::add(&mut tx, &state.clock, user.id, item, id, position, None).await?;
    }
    let reading = answer_one(&mut tx, reading).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(reading)))
}

/// List the Readings of one of your Library Items.
///
/// Open ones first, then newest first: the order that decides the Reading
/// status, so the first is the current one. Another User's item is a 404.
#[utoipa::path(
    get,
    path = "/me/library/items/{id}/readings",
    tag = "readings",
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 200, description = "The item's Readings", body = Vec<Reading>),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_readings(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
) -> Result<Json<Vec<Reading>>, ApiError> {
    require_own_item(&state.db, user.id, item).await?;
    Ok(Json(of_item(&state.db, item).await?))
}

/// An item's Readings, the current one first. The caller has checked that the
/// item is the User's.
async fn of_item(db: &sqlx::PgPool, item: LibraryItemId) -> Result<Vec<Reading>, ApiError> {
    let readings = reading_query!(
        "SELECT",
        // The view's own column is filtered too: on `r`'s alone, every Reading
        // there is gets ranked first.
        "FROM readings r JOIN reading_rank k ON k.id = r.id AND k.library_item_id = $1
         WHERE r.library_item_id = $1
         ORDER BY k.rank",
        item.get()
    )
    .fetch_all(db)
    .await?;
    let mut db = db.acquire().await?;
    answer(&mut db, readings).await
}

/// A change to one of your Readings. Absent fields stay; `null` clears a
/// date. `finished_on: null` puts the Reading back in progress and drops its
/// outcome, unless an outcome is given with it: the Reading then ends on an
/// unknown date. An outcome alone ends a Reading in progress the same way.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateReading {
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Patch<Day>,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Patch<Day>,
    /// Null resets an ended Reading to `finished`; it never resumes one.
    #[serde(default)]
    #[schema(value_type = Option<Outcome>)]
    outcome: Patch<Outcome>,
}

/// Edit one of your Readings.
///
/// Ending a Reading stops its unfinished Sitting, at the start of the Pause if
/// it is paused. Finishing one in progress also logs the end of the book, when
/// the Edition's Length says where that is and there is a day for it. That
/// entry follows a corrected finish date, and goes again once the Reading is no
/// longer finished on a known day, or at all. Another User's item, or a Reading that is not on that
/// item, is a 404.
#[utoipa::path(
    patch,
    path = "/me/library/items/{id}/readings/{reading_id}",
    tag = "readings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    request_body = UpdateReading,
    responses(
        (status = 200, description = "The updated Reading", body = Reading),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, finish before start, or ending a Reading whose timer has run over 24 hours (`sitting_too_long`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
    Json(input): Json<UpdateReading>,
) -> Result<Json<Reading>, ApiError> {
    // Locked until the write below, so a simultaneous edit merges with this
    // one instead of being overwritten by it.
    let mut tx = state.db.begin().await?;
    // Ending a Reading writes a Sitting, so the User's turn comes first.
    sittings::lock_sitter(&mut tx, user.id).await?;
    reading_access::hold_item(&mut tx, user.id, item).await?;
    let current = reading_query!(
        "SELECT",
        "FROM readings r
         JOIN library_items i ON i.id = r.library_item_id
         WHERE r.id = $1 AND i.id = $2 AND i.user_id = $3
         FOR UPDATE OF r",
        reading.get(),
        item.get(),
        user.id.get()
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let before = Standing::of(current.finished_on, current.outcome);
    let (days, after) = edited(current.started_on, before, input)?;
    let updated = reading_query!(
        "UPDATE readings r
         SET started_on = $2, finished_on = $3, outcome = $4, updated_at = $5
         WHERE r.id = $1
         RETURNING",
        "",
        reading.get(),
        days.started_on as Option<Day>,
        days.finished_on as Option<Day>,
        after.outcome() as Option<Outcome>,
        state.clock.now(),
    )
    .fetch_one(&mut *tx)
    .await?;
    match follows(before, after) {
        Follows::Nothing => {}
        Follows::Ends(outcome) => {
            let stopped =
                sittings::stop_for_ending(&mut tx, user.id, reading, state.clock.now()).await?;
            // With no finish date and no timer, the end was reached on no known day.
            let on = days.finished_on.or_else(|| stopped.as_ref().map(|s| s.day));
            if outcome == Outcome::Finished
                && let Some(on) = on
            {
                let entry =
                    progress::add_at_end(&mut tx, &state.clock, user.id, item, reading, on).await?;
                if let (Some(stopped), Some(entry)) = (stopped, entry) {
                    sittings::hold_entry(&mut tx, stopped.sitting, entry).await?;
                }
            }
        }
        Follows::Unfinishes | Follows::Redates(None) => {
            progress::remove_finish_entries(&mut tx, reading).await?;
        }
        Follows::Redates(Some(on)) => {
            progress::move_finish_entries(&mut tx, &state.clock, reading, days, on).await?;
        }
    }
    let reading = answer_one(&mut tx, updated).await?;
    tx.commit().await?;
    Ok(Json(reading))
}

/// Remove one of your Readings.
///
/// The Reading status is derived again from what is left. Another User's
/// item, or a Reading that is not on that item, is a 404.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/readings/{reading_id}",
    tag = "readings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 204, description = "The Reading is removed"),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    reading_access::hold_item(&mut tx, user.id, item).await?;
    let done = sqlx::query!(
        "DELETE FROM readings r USING library_items i
         WHERE r.id = $1 AND r.library_item_id = $2
           AND i.id = r.library_item_id AND i.user_id = $3",
        reading.get(),
        item.get(),
        user.id.get(),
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
    use time::macros::date;

    use super::*;

    #[test]
    fn what_follows_an_edit() {
        use Outcome::{Abandoned, Finished};
        let monday = Some(Day(date!(2026 - 03 - 09)));
        let friday = Some(Day(date!(2026 - 03 - 13)));
        let end = Standing::Ended;
        let open = Standing::Open;
        let done = end(Finished, monday);
        for (before, after, expected) in [
            (open, open, Follows::Nothing),
            (open, done, Follows::Ends(Finished)),
            (open, end(Finished, None), Follows::Ends(Finished)),
            (open, end(Abandoned, monday), Follows::Ends(Abandoned)),
            (done, open, Follows::Unfinishes),
            (done, end(Abandoned, monday), Follows::Unfinishes),
            (done, done, Follows::Nothing),
            (done, end(Finished, friday), Follows::Redates(friday)),
            (done, end(Finished, None), Follows::Redates(None)),
            (end(Abandoned, monday), open, Follows::Nothing),
            (end(Abandoned, monday), done, Follows::Nothing),
        ] {
            assert_eq!(follows(before, after), expected, "{before:?} -> {after:?}");
        }
    }
}
