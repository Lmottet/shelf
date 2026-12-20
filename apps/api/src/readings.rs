//! Readings: many passes through one Library Item, each with optional start
//! and finish dates and an outcome. Reading status is derived from the latest
//! Reading by the `library_item_reading_status` view (see its migration for
//! the exact definition of "latest"; the newest migration redefining it wins).
//!
//! Dates are `YYYY-MM-DD` strings on the wire. Ownership is resolved through
//! `libraries::read(Scope::Own)` and `library_items.library_id`, so another
//! User's item gives the same 404 as a missing one.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, format_description::well_known::Iso8601};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, sessions::internal},
    editions::present,
    error::ApiError,
    items::own_library,
    openapi::Problem,
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadingStatus {
    NotStarted,
    Reading,
    Finished,
    /// The latest Reading was abandoned (did not finish).
    Abandoned,
}

impl ReadingStatus {
    pub(crate) fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "not_started" => Ok(Self::NotStarted),
            "reading" => Ok(Self::Reading),
            "finished" => Ok(Self::Finished),
            "abandoned" => Ok(Self::Abandoned),
            other => Err(ApiError::Internal(format!("reading status {other:?}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Finished,
    Abandoned,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Abandoned => "abandoned",
        }
    }

    fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "finished" => Ok(Self::Finished),
            "abandoned" => Ok(Self::Abandoned),
            other => Err(ApiError::Internal(format!("reading outcome {other:?}"))),
        }
    }
}

/// One pass through a Library Item.
#[derive(Serialize, ToSchema)]
pub struct Reading {
    id: Uuid,
    /// The Library Item this Reading belongs to.
    library_item_id: Uuid,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<String>,
    /// `YYYY-MM-DD`; null means the Reading is in progress.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<String>,
    /// Set whenever `finished_on` is; also `abandoned` with no `finished_on`
    /// (did not finish, date unknown). Null with no `finished_on` means in progress.
    outcome: Option<Outcome>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

struct Row {
    id: Uuid,
    library_item_id: Uuid,
    started_on: Option<Date>,
    finished_on: Option<Date>,
    outcome: Option<String>,
    created_at: OffsetDateTime,
}

impl Row {
    fn into_reading(self) -> Result<Reading, ApiError> {
        Ok(Reading {
            id: self.id,
            library_item_id: self.library_item_id,
            started_on: self.started_on.map(format_date).transpose()?,
            finished_on: self.finished_on.map(format_date).transpose()?,
            outcome: self.outcome.as_deref().map(Outcome::parse).transpose()?,
            created_at: self.created_at,
        })
    }
}

fn format_date(d: Date) -> Result<String, ApiError> {
    d.format(&Iso8601::DATE)
        .map_err(|e| ApiError::Internal(format!("date: {e}")))
}

fn parse_date(field: &str, s: &str) -> Result<Date, ApiError> {
    // Iso8601::DATE also accepts week and ordinal forms; keep one wire shape.
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(ApiError::Validation(format!("{field} must be YYYY-MM-DD")));
    }
    Date::parse(s, &Iso8601::DATE)
        .map_err(|_| ApiError::Validation(format!("{field} must be a date, YYYY-MM-DD")))
}

fn parse_opt(field: &str, s: Option<&str>) -> Result<Option<Date>, ApiError> {
    s.map(|s| parse_date(field, s)).transpose()
}

/// Checks the item is in the caller's Library; otherwise the usual 404.
async fn require_own_item(state: &AppState, user: &AuthUser, item: Uuid) -> Result<(), ApiError> {
    let library = own_library(state, user).await?;
    let found = sqlx::query_scalar!(
        r#"SELECT true AS "found!" FROM library_items WHERE id = $1 AND library_id = $2"#,
        item,
        library
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    found.map(|_| ()).ok_or(ApiError::NotFound)
}

/// Dates and outcome must agree: no finish date means in progress or
/// abandoned (never finished); a finish date defaults the outcome to finished;
/// the finish is not before the start.
fn settle(
    started: Option<Date>,
    finished: Option<Date>,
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
        (None, Some(Outcome::Finished)) => Err(ApiError::Validation(
            "a finished outcome needs a finished_on; without one the Reading is in progress"
                .into(),
        )),
        (None, Some(Outcome::Abandoned)) => Ok(Some(Outcome::Abandoned)),
        (None, None) => Ok(None),
        (Some(_), o) => Ok(Some(o.unwrap_or(Outcome::Finished))),
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewReading {
    /// `YYYY-MM-DD`.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<String>,
    /// `YYYY-MM-DD`. Leave out for a Reading in progress.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<String>,
    /// Defaults to `finished` when `finished_on` is given. `abandoned` needs no
    /// date; `finished` does.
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
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewReading,
    responses(
        (status = 201, description = "The new Reading", body = Reading),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, finish before start, or a finished outcome without a finish date", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<Uuid>,
    Json(input): Json<NewReading>,
) -> Result<(StatusCode, Json<Reading>), ApiError> {
    let started = parse_opt("started_on", input.started_on.as_deref())?;
    let finished = parse_opt("finished_on", input.finished_on.as_deref())?;
    let outcome = settle(started, finished, input.outcome)?;
    require_own_item(&state, &user, item).await?;
    let now = state.clock.now();
    let row = sqlx::query_as!(
        Row,
        "INSERT INTO readings (id, library_item_id, started_on, finished_on, outcome, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)
         RETURNING id, library_item_id, started_on, finished_on, outcome, created_at",
        Uuid::now_v7(),
        item,
        started,
        finished,
        outcome.map(Outcome::as_str),
        now,
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(row.into_reading()?)))
}

/// List the Readings of one of your Library Items.
///
/// Newest first, in the same order that decides the Reading status. Another
/// User's item is a 404.
#[utoipa::path(
    get,
    path = "/me/library/items/{id}/readings",
    tag = "readings",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 200, description = "The item's Readings", body = Vec<Reading>),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn list_readings(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<Uuid>,
) -> Result<Json<Vec<Reading>>, ApiError> {
    require_own_item(&state, &user, item).await?;
    let rows = sqlx::query_as!(
        Row,
        "SELECT id, library_item_id, started_on, finished_on, outcome, created_at
         FROM readings WHERE library_item_id = $1
         ORDER BY COALESCE(started_on, finished_on) DESC NULLS FIRST, created_at DESC, id DESC",
        item,
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(
        rows.into_iter()
            .map(Row::into_reading)
            .collect::<Result<_, _>>()?,
    ))
}

/// A change to one of your Readings. Absent fields stay; `null` clears a
/// date. Clearing `finished_on` drops a `finished` outcome (back in progress)
/// but keeps an `abandoned` one; send `outcome: null` too to resume it.
#[derive(Deserialize, ToSchema)]
pub struct UpdateReading {
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Option<String>>,
    /// `finished` needs a finish date; `abandoned` does not. Null resets to
    /// `finished` when there is a finish date, else to in progress.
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
    security(("bearer" = []), ("cookie" = [])),
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    request_body = UpdateReading,
    responses(
        (status = 200, description = "The updated Reading", body = Reading),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, finish before start, or a finished outcome without a finish date", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn update_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(Uuid, Uuid)>,
    Json(input): Json<UpdateReading>,
) -> Result<Json<Reading>, ApiError> {
    let started = input
        .started_on
        .map(|v| parse_opt("started_on", v.as_deref()))
        .transpose()?;
    let finished = input
        .finished_on
        .map(|v| parse_opt("finished_on", v.as_deref()))
        .transpose()?;
    require_own_item(&state, &user, item).await?;
    let current = sqlx::query_as!(
        Row,
        "SELECT id, library_item_id, started_on, finished_on, outcome, created_at
         FROM readings WHERE id = $1 AND library_item_id = $2",
        reading,
        item,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or(ApiError::NotFound)?;
    let started = started.unwrap_or(current.started_on);
    let finished = finished.unwrap_or(current.finished_on);
    let outcome = match input.outcome {
        Some(Some(o)) => Some(o),
        Some(None) => None,
        None => current
            .outcome
            .as_deref()
            .map(Outcome::parse)
            .transpose()?
            // Without a finish date only an abandoned outcome can survive.
            .filter(|o| finished.is_some() || *o == Outcome::Abandoned),
    };
    let outcome = settle(started, finished, outcome)?;
    let row = sqlx::query_as!(
        Row,
        "UPDATE readings SET started_on = $3, finished_on = $4, outcome = $5, updated_at = $6
         WHERE id = $1 AND library_item_id = $2
         RETURNING id, library_item_id, started_on, finished_on, outcome, created_at",
        reading,
        item,
        started,
        finished,
        outcome.map(Outcome::as_str),
        state.clock.now(),
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    Ok(Json(row.into_reading()?))
}

/// Remove one of your Readings.
///
/// The Reading status is derived again from what is left. Another User's
/// item, or a Reading that is not on that item, is a 404.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/readings/{reading_id}",
    tag = "readings",
    security(("bearer" = []), ("cookie" = [])),
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 204, description = "The Reading is removed"),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn remove_reading(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    require_own_item(&state, &user, item).await?;
    let done = sqlx::query!(
        "DELETE FROM readings WHERE id = $1 AND library_item_id = $2",
        reading,
        item
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
