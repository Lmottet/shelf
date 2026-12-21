//! Readings: many passes through one Library Item, each with optional start
//! and finish dates and an outcome. Reading status is derived from the latest
//! Reading by the `library_item_reading_status` view (see its migration for
//! the exact definition of "latest"; the newest migration redefining it wins).
//!
//! Outcome semantics: `finished` and `abandoned` (did not finish, DNF) both
//! need `finished_on`. For an abandoned Reading it is the date the User
//! stopped reading. No finish date means the Reading is in progress.
//!
//! Dates are `YYYY-MM-DD` strings on the wire. Every query names the
//! owner, so another User's item gives the same 404 as a missing one.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, format_description::well_known::Iso8601};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::present,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{LibraryItemId, ReadingId},
    items::require_own_item,
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Outcome {
    Finished,
    Abandoned,
}

/// One pass through a Library Item.
#[derive(Serialize, ToSchema)]
pub struct Reading {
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
}

/// A calendar date, `YYYY-MM-DD` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(transparent)]
struct Day(Date);

impl Serialize for Day {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let text = self.0.format(&Iso8601::DATE);
        s.serialize_str(&text.map_err(serde::ser::Error::custom)?)
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        // Iso8601::DATE also accepts week and ordinal forms; keep one wire shape.
        let b = s.as_bytes();
        let shaped = b.len() == 10 && b[4] == b'-' && b[7] == b'-';
        let date = shaped
            .then(|| Date::parse(&s, &Iso8601::DATE).ok())
            .flatten();
        date.map(Day)
            .ok_or_else(|| serde::de::Error::custom("must be a date, YYYY-MM-DD"))
    }
}

/// `query_as!(Reading, ..)` with the columns filled in between `$before` and
/// `$after`. The table is always called `r`.
macro_rules! reading_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            Reading,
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
pub struct NewReading {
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
}

/// Record a Reading on one of your Library Items.
///
/// Allowed on any item, Wishlist included. Without a finish date the Reading
/// is in progress. Another User's item is a 404.
#[utoipa::path(
    post,
    path = "/me/library/items/{id}/readings",
    tag = "readings",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewReading,
    responses(
        (status = 201, description = "The new Reading", body = Reading),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, finish before start, or an outcome without a finish date", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewReading>,
) -> Result<(StatusCode, Json<Reading>), ApiError> {
    let outcome = settle(input.started_on, input.finished_on, input.outcome)?;
    let reading = reading_query!(
        "INSERT INTO readings AS r
             (id, library_item_id, started_on, finished_on, outcome, created_at, updated_at)
         SELECT $1, i.id, $4, $5, $6, $7, $7
         FROM library_items i JOIN libraries l ON l.id = i.library_id
         WHERE i.id = $2 AND l.user_id = $3
         RETURNING",
        "",
        Uuid::now_v7(),
        item.get(),
        user.id.get(),
        input.started_on as Option<Day>,
        input.finished_on as Option<Day>,
        outcome as Option<Outcome>,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(reading)))
}

/// List the Readings of one of your Library Items.
///
/// Newest first, in the same order that decides the Reading status. Another
/// User's item is a 404.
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
pub async fn list_readings(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
) -> Result<Json<Vec<Reading>>, ApiError> {
    require_own_item(&state.db, user.id, item).await?;
    let readings = reading_query!(
        "SELECT",
        "FROM readings r WHERE r.library_item_id = $1
         ORDER BY COALESCE(r.started_on, r.finished_on) DESC NULLS FIRST,
                  r.created_at DESC, r.id DESC",
        item.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(readings))
}

/// A change to one of your Readings. Absent fields stay; `null` clears a
/// date. Clearing `finished_on` puts the Reading back in progress and drops
/// its outcome.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateReading {
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Option<Day>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Option<Day>>,
    /// Needs a finish date. Null resets to `finished`.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Outcome>)]
    outcome: Option<Option<Outcome>>,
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
pub async fn update_reading(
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
         JOIN libraries l ON l.id = i.library_id
         WHERE r.id = $1 AND i.id = $2 AND l.user_id = $3
         FOR UPDATE OF r",
        reading.get(),
        item.get(),
        user.id.get()
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let started = input.started_on.unwrap_or(current.started_on);
    let finished = input.finished_on.unwrap_or(current.finished_on);
    let outcome = match input.outcome {
        Some(given) => given,
        // An outcome only survives while there is still a finish date.
        None => current.outcome.filter(|_| finished.is_some()),
    };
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
    tx.commit().await?;
    Ok(Json(updated))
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
pub async fn remove_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM readings r USING library_items i, libraries l
         WHERE r.id = $1 AND r.library_item_id = $2
           AND i.id = r.library_item_id AND l.id = i.library_id AND l.user_id = $3",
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
