//! Readings: many passes through one Library Item, each with optional start
//! and finish dates and an outcome. Reading status is derived from the current
//! Reading: rank 1 in the `reading_rank` view, which both the status view and
//! the Readings list read, so "current" has one definition: an open Reading
//! before any finished one, then the newest start or finish date.
//!
//! Outcome semantics: `finished` and `abandoned` (did not finish, DNF) both
//! need `finished_on`. For an abandoned Reading it is the date the User
//! stopped reading. No finish date means the Reading is in progress.
//!
//! Dates are `YYYY-MM-DD` strings on the wire. Every User reads the Readings of
//! every Library (ADR 0014) through [`list_library_item_readings`]. Every other
//! query names the owner, so another User's item gives the same 404 as a
//! missing one.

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
    ids::{EditionId, LibraryId, LibraryItemId, ReadingId},
    items::{require_item_in, require_own_item},
    progress::{self, Progress},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Outcome {
    Finished,
    Abandoned,
}

/// One pass through a Library Item.
#[derive(Serialize, ToSchema)]
pub(crate) struct Reading {
    id: Uuid,
    /// The Library Item this Reading belongs to.
    library_item_id: Uuid,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null means the Reading is in progress.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// Set exactly when `finished_on` is. For `abandoned`, `finished_on` is the
    /// date the User stopped reading (the DNF date).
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

/// Dates and outcome must agree: no finish date means no outcome; a finish
/// date defaults the outcome to finished; the finish is not before the start.
/// An abandoned Reading is dated by when the User stopped, so it needs a
/// finish date like a finished one.
fn settle(
    started: Option<Day>,
    finished: Option<Day>,
    outcome: Option<Outcome>,
) -> Result<Option<Outcome>, ApiError> {
    if let (Some(s), Some(f)) = (started, finished)
        && f < s
    {
        return Err(ApiError::Validation(
            "finished_on cannot be before started_on".into(),
        ));
    }
    match (finished, outcome) {
        (None, Some(_)) => Err(ApiError::Validation(
            "an outcome needs a finished_on; without one the Reading is in progress".into(),
        )),
        (None, None) => Ok(None),
        (Some(_), o) => Ok(Some(o.unwrap_or(Outcome::Finished))),
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewReading {
    /// `YYYY-MM-DD`.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`. Leave out for a Reading in progress.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// Defaults to `finished` when `finished_on` is given; not allowed without it.
    /// Use `abandoned` for a did-not-finish; `finished_on` is then the date the
    /// User stopped reading.
    outcome: Option<Outcome>,
    /// Where you already are: logged as a first Progress entry dated today in
    /// Europe/Paris, in the unit of the Edition's Format, within the same
    /// bounds as `add_progress_entry`. Not allowed with `finished_on`.
    #[schema(value_type = Option<i32>)]
    position: Option<i64>,
    /// The Edition's missing Length, filled as by `fill_edition_length`: on a
    /// shared Edition a field already set keeps its value, on your own manual
    /// Edition it is overwritten.
    length: Option<LengthChange>,
}

/// Record a Reading on one of your Library Items.
///
/// Allowed on any item, Wishlist included. Without a finish date the Reading
/// is in progress. Another User's item is a 404.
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
        (status = 422, description = "Bad date, finish before start, an outcome without a finish date, `position` with `finished_on`, a position out of bounds (`progress_out_of_bounds`), a `position` on a Reading that starts after today (`entry_date_out_of_range`), or a bad Length", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewReading>,
) -> Result<(StatusCode, Json<Reading>), ApiError> {
    let outcome = settle(input.started_on, input.finished_on, input.outcome)?;
    if input.position.is_some() && input.finished_on.is_some() {
        return Err(ApiError::Validation(
            "position cannot be given with finished_on: only a Reading in progress has one".into(),
        ));
    }
    let now = state.clock.now();
    let id = ReadingId::new();
    let mut tx = state.db.begin().await?;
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

/// An item's Readings, the current one first. Who may read them is the
/// caller's call.
async fn of_item(db: &sqlx::PgPool, item: LibraryItemId) -> Result<Vec<Reading>, ApiError> {
    let readings = reading_query!(
        "SELECT",
        "FROM readings r JOIN reading_rank k ON k.id = r.id
         WHERE r.library_item_id = $1
         ORDER BY k.rank",
        item.get()
    )
    .fetch_all(db)
    .await?;
    let mut db = db.acquire().await?;
    answer(&mut db, readings).await
}

/// List the Readings of an item in any Library.
///
/// Open ones first, then newest first: the order that decides the Reading
/// status, so the first is the current one.
#[utoipa::path(
    get,
    path = "/libraries/{id}/items/{item_id}/readings",
    tag = "readings",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("item_id" = Uuid, Path, description = "Library Item id"),
    ),
    responses(
        (status = 200, description = "The item's Readings", body = Vec<Reading>),
        (status = 404, description = "No such Library, or the item is not in it", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_library_item_readings(
    _: AuthUser,
    State(state): State<AppState>,
    Path((library, item)): Path<(LibraryId, LibraryItemId)>,
) -> Result<Json<Vec<Reading>>, ApiError> {
    require_item_in(&state.db, library, item).await?;
    Ok(Json(of_item(&state.db, item).await?))
}

/// A change to one of your Readings. Absent fields stay; `null` clears a
/// date. Clearing `finished_on` puts the Reading back in progress and drops
/// its outcome.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateReading {
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Patch<Day>,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Patch<Day>,
    /// Needs a finish date. Null resets to `finished`.
    #[serde(default)]
    #[schema(value_type = Option<Outcome>)]
    outcome: Patch<Outcome>,
}

/// Edit one of your Readings.
///
/// Another User's item, or a Reading that is not on that item, is a 404.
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
        (status = 422, description = "Bad date, finish before start, or an outcome without a finish date", body = Problem, content_type = "application/problem+json"),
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
    let started = input.started_on.or(current.started_on);
    let finished = input.finished_on.or(current.finished_on);
    // An outcome only survives while there is still a finish date.
    let kept = current.outcome.filter(|_| finished.is_some());
    let outcome = input.outcome.or(kept);
    let outcome = settle(started, finished, outcome)?;
    let updated = reading_query!(
        "UPDATE readings r
         SET started_on = $2, finished_on = $3, outcome = $4, updated_at = $5
         WHERE r.id = $1
         RETURNING",
        "",
        reading.get(),
        started as Option<Day>,
        finished as Option<Day>,
        outcome as Option<Outcome>,
        state.clock.now(),
    )
    .fetch_one(&mut *tx)
    .await?;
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
    let done = sqlx::query!(
        "DELETE FROM readings r USING library_items i
         WHERE r.id = $1 AND r.library_item_id = $2
           AND i.id = r.library_item_id AND i.user_id = $3",
        reading.get(),
        item.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
