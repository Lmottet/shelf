//! Sittings: one stretch of reading or listening within a Reading. A running
//! one (no end yet) is the User's timer: one at a time, and nothing but the
//! User ever stops it. A Sitting carries no position: Progress entries are
//! records of their own.
//!
//! A User's Sittings never overlap, a running one reaching to any later
//! instant, and each is at most 24 hours and not in the future. Every write
//! takes its turn on the User's row, so two cannot pass the check together.
//!
//! Every User reads the ended Sittings of every Library (ADR 0014) through
//! [`list_library_item_sittings`]; a running one is its owner's alone.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{ApiError, Problem, ProblemCode, on_constraint},
    extract::{Json, Path},
    ids::{LibraryId, LibraryItemId, ReadingId, SittingId, UserId},
    state::AppState,
};

/// The longest a Sitting can be.
const LONGEST: Duration = Duration::hours(24);

/// One Sitting of a Reading.
#[derive(Serialize, ToSchema)]
pub(crate) struct Sitting {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// Null while the timer runs.
    #[serde(with = "time::serde::rfc3339::option")]
    ended_at: Option<OffsetDateTime>,
}

/// The timer that is running, with the book it is on.
#[derive(Serialize, ToSchema)]
pub(crate) struct RunningSitting {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    item_id: Uuid,
    reading_id: Uuid,
    edition_id: Uuid,
    /// The Edition's title.
    title: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Timer {
    /// Null when no timer runs.
    sitting: Option<RunningSitting>,
}

/// Times are kept to the minute, which is all a User sees or types: one Sitting
/// can then start at the minute another is shown to end.
fn to_minute(at: OffsetDateTime) -> OffsetDateTime {
    at - Duration::seconds(at.second().into()) - Duration::nanoseconds(at.nanosecond().into())
}

/// Takes the User's turn at writing Sittings, until the transaction ends.
async fn lock_sitter(conn: &mut PgConnection, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE",
        user.get()
    )
    .fetch_one(conn)
    .await?;
    Ok(())
}

/// Whether the owner's Reading has ended; 404 for anyone else's, or a Reading
/// not on that item. `FOR UPDATE`, so that it does not end under the caller.
async fn lock_own_reading(
    conn: &mut PgConnection,
    owner: UserId,
    item: LibraryItemId,
    reading: ReadingId,
) -> Result<bool, ApiError> {
    sqlx::query_scalar!(
        r#"SELECT r.outcome IS NOT NULL AS "ended!"
           FROM readings r
           JOIN library_items i ON i.id = r.library_item_id
           WHERE r.id = $1 AND i.id = $2 AND i.user_id = $3
           FOR UPDATE OF r"#,
        reading.get(),
        item.get(),
        owner.get()
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)
}

/// The Sitting of the owner's Reading; 404 otherwise.
async fn own_sitting(
    conn: &mut PgConnection,
    owner: UserId,
    reading: ReadingId,
    sitting: SittingId,
) -> Result<Sitting, ApiError> {
    sqlx::query_as!(
        Sitting,
        "SELECT id, started_at, ended_at FROM sittings
         WHERE id = $1 AND reading_id = $2 AND user_id = $3",
        sitting.get(),
        reading.get(),
        owner.get()
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)
}

fn refused(code: ProblemCode, detail: &'static str) -> ApiError {
    ApiError::Refused {
        code,
        detail: detail.into(),
    }
}

/// Holds `from` to `to` (none: still running) to the rules, against the
/// owner's other Sittings than `this`.
async fn check(
    conn: &mut PgConnection,
    owner: UserId,
    this: SittingId,
    from: OffsetDateTime,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    if to.unwrap_or(from).max(from) > now {
        return Err(refused(
            ProblemCode::SittingInFuture,
            "a Sitting cannot be in the future",
        ));
    }
    if let Some(to) = to {
        if to < from {
            return Err(refused(
                ProblemCode::SittingBackwards,
                "ended_at must not be before started_at",
            ));
        }
        if to - from > LONGEST {
            return Err(refused(
                ProblemCode::SittingTooLong,
                "a Sitting lasts 24 hours at most",
            ));
        }
    }
    // Half open, so that one may start where another ends.
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM sittings
               WHERE user_id = $1 AND id <> $2
                 AND (ended_at IS NULL OR ended_at > $3)
                 AND ($4::timestamptz IS NULL OR started_at < $4)
           ) AS "taken!""#,
        owner.get(),
        this.get(),
        from,
        to
    )
    .fetch_one(conn)
    .await?;
    if taken {
        return Err(refused(
            ProblemCode::SittingOverlap,
            "these times overlap another of your Sittings",
        ));
    }
    Ok(())
}

async fn insert(
    conn: &mut PgConnection,
    owner: UserId,
    reading: ReadingId,
    from: OffsetDateTime,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<Sitting, ApiError> {
    let (from, to) = (to_minute(from), to.map(to_minute));
    let id = SittingId::new();
    check(conn, owner, id, from, to, now).await?;
    sqlx::query_as!(
        Sitting,
        "INSERT INTO sittings
             (id, user_id, reading_id, started_at, ended_at, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)
         RETURNING id, started_at, ended_at",
        id.get(),
        owner.get(),
        reading.get(),
        from,
        to,
        now
    )
    .fetch_one(conn)
    .await
    .map_err(on_constraint(
        "sittings_running_key",
        ApiError::SittingRunning,
    ))
}

async fn set_times(
    conn: &mut PgConnection,
    owner: UserId,
    sitting: SittingId,
    from: OffsetDateTime,
    to: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<Sitting, ApiError> {
    let (from, to) = (to_minute(from), to.map(to_minute));
    check(conn, owner, sitting, from, to, now).await?;
    Ok(sqlx::query_as!(
        Sitting,
        "UPDATE sittings SET started_at = $3, ended_at = $4, updated_at = $5
         WHERE id = $1 AND user_id = $2
         RETURNING id, started_at, ended_at",
        sitting.get(),
        owner.get(),
        from,
        to,
        now
    )
    .fetch_one(conn)
    .await?)
}

/// Get your running timer.
///
/// With the book it is on, or nothing when none runs.
#[utoipa::path(
    get,
    operation_id = "get_running_sitting",
    path = "/me/sittings/running",
    tag = "sittings",
    responses((status = 200, description = "The running Sitting, or none", body = Timer))
)]
pub(crate) async fn running(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Timer>, ApiError> {
    let sitting = sqlx::query_as!(
        RunningSitting,
        "SELECT s.id, s.started_at, i.id AS item_id, s.reading_id,
                e.id AS edition_id, e.title
         FROM sittings s
         JOIN readings r ON r.id = s.reading_id
         JOIN library_items i ON i.id = r.library_item_id
         JOIN editions e ON e.id = i.edition_id
         WHERE s.user_id = $1 AND s.ended_at IS NULL",
        user.id.get()
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(Json(Timer { sitting }))
}

/// Start the timer on one of your open Readings.
///
/// It runs until you stop it. One runs at a time: stop the other one first.
#[utoipa::path(
    post,
    operation_id = "start_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/start",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 201, description = "The running Sitting", body = Sitting),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A timer is already running (`sitting_running`), or the Reading is finished or abandoned (`reading_closed`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn start(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
) -> Result<(StatusCode, Json<Sitting>), ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    if lock_own_reading(&mut tx, user.id, item, reading).await? {
        return Err(ApiError::ReadingClosed);
    }
    let is_running = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM sittings WHERE user_id = $1 AND ended_at IS NULL
           ) AS "running!""#,
        user.id.get()
    )
    .fetch_one(&mut *tx)
    .await?;
    if is_running {
        return Err(ApiError::SittingRunning);
    }
    let now = state.clock.now();
    let sitting = insert(&mut tx, user.id, reading, now, None, now).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(sitting)))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewSitting {
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    ended_at: OffsetDateTime,
}

/// Add a past Sitting by hand.
///
/// Allowed on any Reading, finished ones included.
#[utoipa::path(
    post,
    operation_id = "add_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    request_body = NewSitting,
    responses(
        (status = 201, description = "The new Sitting", body = Sitting),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Times in the future (`sitting_in_future`), ending before they start (`sitting_backwards`), over 24 hours (`sitting_too_long`), overlapping another Sitting (`sitting_overlap`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn add(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
    Json(input): Json<NewSitting>,
) -> Result<(StatusCode, Json<Sitting>), ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let sitting = insert(
        &mut tx,
        user.id,
        reading,
        input.started_at,
        Some(input.ended_at),
        state.clock.now(),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(sitting)))
}

/// Times to set on a Sitting. What is left out keeps its value.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SittingTimes {
    #[serde(default, with = "time::serde::rfc3339::option")]
    started_at: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    ended_at: Option<OffsetDateTime>,
}

/// Stop the running timer.
///
/// It ends now, unless an end is given. Allowed whatever became of the Reading
/// since it started.
#[utoipa::path(
    post,
    operation_id = "stop_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/{sitting_id}/stop",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("sitting_id" = Uuid, Path, description = "Sitting id"),
    ),
    request_body = SittingTimes,
    responses(
        (status = 200, description = "The ended Sitting", body = Sitting),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "It was already stopped (`sitting_stopped`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Times in the future (`sitting_in_future`), ending before they start (`sitting_backwards`), over 24 hours (`sitting_too_long`), overlapping another Sitting (`sitting_overlap`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn stop(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
    Json(input): Json<SittingTimes>,
) -> Result<Json<Sitting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let held = own_sitting(&mut tx, user.id, reading, sitting).await?;
    if held.ended_at.is_some() {
        return Err(ApiError::SittingStopped);
    }
    let now = state.clock.now();
    let from = input.started_at.unwrap_or(held.started_at);
    let to = input.ended_at.unwrap_or(now);
    let stopped = set_times(&mut tx, user.id, sitting, from, Some(to), now).await?;
    tx.commit().await?;
    Ok(Json(stopped))
}

/// Correct the times of one of your Sittings.
///
/// A time left out keeps its value.
#[utoipa::path(
    patch,
    operation_id = "update_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/{sitting_id}",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("sitting_id" = Uuid, Path, description = "Sitting id"),
    ),
    request_body = SittingTimes,
    responses(
        (status = 200, description = "The updated Sitting", body = Sitting),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Times in the future (`sitting_in_future`), ending before they start (`sitting_backwards`), over 24 hours (`sitting_too_long`), overlapping another Sitting (`sitting_overlap`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
    Json(input): Json<SittingTimes>,
) -> Result<Json<Sitting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let held = own_sitting(&mut tx, user.id, reading, sitting).await?;
    let from = input.started_at.unwrap_or(held.started_at);
    let to = input.ended_at.or(held.ended_at);
    let changed = set_times(&mut tx, user.id, sitting, from, to, state.clock.now()).await?;
    tx.commit().await?;
    Ok(Json(changed))
}

/// Remove one of your Sittings.
///
/// A running one too, whatever became of its Reading.
#[utoipa::path(
    delete,
    operation_id = "remove_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/{sitting_id}",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("sitting_id" = Uuid, Path, description = "Sitting id"),
    ),
    responses(
        (status = 204, description = "The Sitting is removed"),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let done = sqlx::query!(
        "DELETE FROM sittings WHERE id = $1 AND reading_id = $2 AND user_id = $3",
        sitting.get(),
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

/// List the Sittings of one of your Readings.
///
/// Newest first, a running one included.
#[utoipa::path(
    get,
    operation_id = "list_sittings",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 200, description = "The Reading's Sittings", body = Vec<Sitting>),
        (status = 404, description = "No such Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading)): Path<(LibraryItemId, ReadingId)>,
) -> Result<Json<Vec<Sitting>>, ApiError> {
    sqlx::query!(
        "SELECT r.id FROM readings r
         JOIN library_items i ON i.id = r.library_item_id
         WHERE r.id = $1 AND i.id = $2 AND i.user_id = $3",
        reading.get(),
        item.get(),
        user.id.get()
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let sittings = sqlx::query_as!(
        Sitting,
        "SELECT id, started_at, ended_at FROM sittings
         WHERE reading_id = $1 AND user_id = $2
         ORDER BY started_at DESC, id DESC",
        reading.get(),
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(sittings))
}

/// List the Sittings of a Reading in any Library.
///
/// Newest first. A running one is left out until it is stopped.
#[utoipa::path(
    get,
    operation_id = "list_library_item_sittings",
    path = "/libraries/{id}/items/{item_id}/readings/{reading_id}/sittings",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("item_id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
    ),
    responses(
        (status = 200, description = "The Reading's ended Sittings", body = Vec<Sitting>),
        (status = 404, description = "No such Reading on that item in that Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_library_item_sittings(
    _: AuthUser,
    State(state): State<AppState>,
    Path((library, item, reading)): Path<(LibraryId, LibraryItemId, ReadingId)>,
) -> Result<Json<Vec<Sitting>>, ApiError> {
    sqlx::query!(
        "SELECT r.id FROM readings r
         JOIN library_items i ON i.id = r.library_item_id
         WHERE r.id = $1 AND i.id = $2 AND i.library_id = $3",
        reading.get(),
        item.get(),
        library.get()
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let sittings = sqlx::query_as!(
        Sitting,
        "SELECT id, started_at, ended_at FROM sittings
         WHERE reading_id = $1 AND ended_at IS NOT NULL
         ORDER BY started_at DESC, id DESC",
        reading.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(sittings))
}
