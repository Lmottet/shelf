//! Sittings: one stretch of reading or listening within a Reading. A running
//! one (no end yet) is the User's timer: one at a time, and nothing but the
//! User ever stops it, or ends its Reading. It can be paused: a Pause is not
//! reading time, and each is kept. Stopping the timer says where you are, as a
//! Progress entry the Sitting is linked to; a Sitting added by hand has none.
//!
//! A User's Sittings never overlap, a running one reaching to any later
//! instant, and each is at most 24 hours, Pauses included, and not in the
//! future. Its Pauses stay within its times. Every write takes its turn on the
//! User's row, so two cannot pass the check together.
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
    clock::in_paris,
    day::Day,
    editions::Format,
    error::{ApiError, Problem, ProblemCode, on_constraint},
    extract::{Json, Path},
    ids::{LibraryId, LibraryItemId, ProgressEntryId, ReadingId, SittingId, UserId},
    progress::{self, ProgressUnit},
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
    /// Null while the timer runs or is paused.
    #[serde(with = "time::serde::rfc3339::option")]
    ended_at: Option<OffsetDateTime>,
    /// Since when the timer is paused; null while it runs, and once stopped.
    #[serde(with = "time::serde::rfc3339::option")]
    paused_at: Option<OffsetDateTime>,
    /// How long its ended Pauses lasted together: not reading time.
    paused_seconds: i64,
    /// The whole minutes read, from start to end less the Pauses; null until
    /// it is stopped.
    read_minutes: Option<i64>,
}

/// `query_as!(Sitting, ..)` with the columns filled in before `$after`. The
/// table is always called `s`.
macro_rules! sitting_query {
    ($after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            Sitting,
            r#"SELECT s.id, s.started_at, s.ended_at,
                      (SELECT p.paused_at FROM sitting_pauses p
                       WHERE p.sitting_id = s.id AND p.resumed_at IS NULL) AS paused_at,
                      pauses.seconds AS "paused_seconds!",
                      CASE WHEN s.ended_at IS NOT NULL THEN GREATEST(0,
                          EXTRACT(EPOCH FROM s.ended_at - s.started_at)::bigint - pauses.seconds
                      ) / 60 END AS "read_minutes?"
               FROM sittings s
               CROSS JOIN LATERAL (
                   SELECT COALESCE(SUM(EXTRACT(EPOCH FROM p.resumed_at - p.paused_at)), 0)::bigint
                       AS seconds
                   FROM sitting_pauses p WHERE p.sitting_id = s.id
               ) pauses "#
                + $after,
            $($arg),*
        )
    };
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
    /// Since when it is paused; null while it runs.
    #[serde(with = "time::serde::rfc3339::option")]
    paused_at: Option<OffsetDateTime>,
    /// How long its ended Pauses lasted together.
    paused_seconds: i64,
    /// What stopping it asks for; null once its Reading has ended.
    asks: Option<AskedPosition>,
}

/// The position to give when stopping.
#[derive(Serialize, ToSchema)]
pub(crate) struct AskedPosition {
    /// The unit of the Edition's Format.
    unit: ProgressUnit,
    /// Where the Reading stands in that unit, if it was logged.
    current: Option<i32>,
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
pub(crate) async fn lock_sitter(conn: &mut PgConnection, user: UserId) -> Result<(), sqlx::Error> {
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
    sitting_query!(
        "WHERE s.id = $1 AND s.reading_id = $2 AND s.user_id = $3",
        sitting.get(),
        reading.get(),
        owner.get()
    )
    .fetch_optional(conn)
    .await?
    .ok_or(ApiError::NotFound)
}

/// A Sitting just written, as it now stands.
async fn written(conn: &mut PgConnection, sitting: SittingId) -> Result<Sitting, sqlx::Error> {
    sitting_query!("WHERE s.id = $1", sitting.get())
        .fetch_one(conn)
        .await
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
    let cut = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM sitting_pauses
               WHERE sitting_id = $1
                 AND (paused_at < $2 OR COALESCE(resumed_at, paused_at) > $3)
           ) AS "cut!""#,
        this.get(),
        from,
        to
    )
    .fetch_one(&mut *conn)
    .await?;
    if cut {
        return Err(refused(
            ProblemCode::SittingPauseOutside,
            "a Sitting's times cannot cut into its Pauses",
        ));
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
    sqlx::query!(
        "INSERT INTO sittings
             (id, user_id, reading_id, started_at, ended_at, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
        id.get(),
        owner.get(),
        reading.get(),
        from,
        to,
        now
    )
    .execute(&mut *conn)
    .await
    .map_err(on_constraint(
        "sittings_running_key",
        ApiError::SittingRunning,
    ))?;
    Ok(written(conn, id).await?)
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
    sqlx::query!(
        "UPDATE sittings SET started_at = $3, ended_at = $4, updated_at = $5
         WHERE id = $1 AND user_id = $2",
        sitting.get(),
        owner.get(),
        from,
        to,
        now
    )
    .execute(&mut *conn)
    .await?;
    Ok(written(conn, sitting).await?)
}

/// Stops an unfinished Sitting at `at`, or where it was paused if that is
/// earlier: the Pause it was left in never ended, so it is no longer one.
async fn end(
    conn: &mut PgConnection,
    owner: UserId,
    held: &Sitting,
    from: OffsetDateTime,
    at: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Sitting, ApiError> {
    let id = SittingId::from(held.id);
    let to = held.paused_at.map_or(at, |paused| paused.min(at));
    sqlx::query!(
        "DELETE FROM sitting_pauses WHERE sitting_id = $1 AND resumed_at IS NULL",
        id.get()
    )
    .execute(&mut *conn)
    .await?;
    set_times(conn, owner, id, from, Some(to), now).await
}

/// A Sitting that ending its Reading stopped.
pub(crate) struct Stopped {
    pub(crate) sitting: SittingId,
    /// The day it counts on.
    pub(crate) day: Day,
}

/// The day a Sitting counts on, in Europe/Paris: the one it started, even when
/// it runs past midnight. The Streak and the Progress entry saved on stop agree.
fn day_of(started_at: OffsetDateTime) -> Day {
    Day(in_paris(started_at).date())
}

/// Stops the unfinished Sitting of the owner's Reading, if it has one, because
/// the Reading is ending. Refused for a timer that has run over 24 hours: its
/// end has to be typed. The caller holds [`lock_sitter`].
pub(crate) async fn stop_for_ending(
    conn: &mut PgConnection,
    owner: UserId,
    reading: ReadingId,
    now: OffsetDateTime,
) -> Result<Option<Stopped>, ApiError> {
    let Some(held) = sitting_query!(
        "WHERE s.reading_id = $1 AND s.user_id = $2 AND s.ended_at IS NULL",
        reading.get(),
        owner.get()
    )
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    let stopped = end(conn, owner, &held, held.started_at, to_minute(now), now).await?;
    Ok(Some(Stopped {
        sitting: SittingId::from(stopped.id),
        day: day_of(stopped.started_at),
    }))
}

/// Keeps the Progress entry saved when a Sitting ended.
pub(crate) async fn hold_entry(
    conn: &mut PgConnection,
    sitting: SittingId,
    entry: ProgressEntryId,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO sitting_entries (sitting_id, entry_id) VALUES ($1, $2)",
        sitting.get(),
        entry.get()
    )
    .execute(conn)
    .await?;
    Ok(())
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
    let held = sitting_query!("WHERE s.user_id = $1 AND s.ended_at IS NULL", user.id.get())
        .fetch_optional(&state.db)
        .await?;
    let Some(held) = held else {
        return Ok(Json(Timer { sitting: None }));
    };
    // None when it was removed since.
    let row = sqlx::query!(
        r#"SELECT i.id AS item_id, s.reading_id,
                  e.id AS edition_id, e.title, e.format AS "format: Format",
                  r.outcome IS NOT NULL AS "ended!"
           FROM sittings s
           JOIN readings r ON r.id = s.reading_id
           JOIN library_items i ON i.id = r.library_item_id
           JOIN editions e ON e.id = i.edition_id
           WHERE s.id = $1"#,
        held.id
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else {
        return Ok(Json(Timer { sitting: None }));
    };
    let asks = if row.ended {
        None
    } else {
        let unit = ProgressUnit::of(row.format);
        let current = progress::of_readings(&state.db, &[row.reading_id])
            .await?
            .remove(&row.reading_id)
            .and_then(|held| held.position_in(unit));
        Some(AskedPosition { unit, current })
    };
    let sitting = Some(RunningSitting {
        id: held.id,
        started_at: held.started_at,
        item_id: row.item_id,
        reading_id: row.reading_id,
        edition_id: row.edition_id,
        title: row.title,
        paused_at: held.paused_at,
        paused_seconds: held.paused_seconds,
        asks,
    });
    Ok(Json(Timer { sitting }))
}

/// Start the timer on one of your open Readings.
///
/// It runs until you stop it, or end its Reading. One is unfinished at a time,
/// paused or not: stop the other one first.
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

/// Stop the running or paused timer.
///
/// It ends now, unless an end is given; a paused one ends no later than where
/// it was paused, and that Pause is not counted. While the Reading is in
/// progress `position` is required, and logged as a Progress entry dated the
/// day the Sitting started.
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
    request_body = SittingStop,
    responses(
        (status = 200, description = "The ended Sitting", body = Sitting),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "It was already stopped (`sitting_stopped`), or a `position` was given for an ended Reading (`reading_closed`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Times in the future (`sitting_in_future`), ending before they start (`sitting_backwards`), over 24 hours (`sitting_too_long`), overlapping another Sitting (`sitting_overlap`), cutting into a Pause (`sitting_pause_outside`), a position missing or out of bounds (`progress_out_of_bounds`), or a bad field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn stop(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
    Json(input): Json<SittingStop>,
) -> Result<Json<Sitting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    let is_reading_ended = lock_own_reading(&mut tx, user.id, item, reading).await?;
    let held = own_sitting(&mut tx, user.id, reading, sitting).await?;
    if held.ended_at.is_some() {
        return Err(ApiError::SittingStopped);
    }
    let now = state.clock.now();
    let from = input.started_at.unwrap_or(held.started_at);
    let pressed = now - Duration::seconds(input.ended_seconds_ago.unwrap_or(0).into());
    let at = to_minute(input.ended_at.unwrap_or(pressed));
    let stopped = end(&mut tx, user.id, &held, from, at, now).await?;
    if let Some(position) = input.position {
        let entry = progress::add_on_or_after_start(
            &mut tx,
            &state.clock,
            user.id,
            item,
            reading,
            position,
            day_of(stopped.started_at),
        )
        .await?;
        hold_entry(&mut tx, sitting, entry).await?;
    } else if !is_reading_ended {
        return Err(ApiError::Validation(
            "position is required while the Reading is in progress".into(),
        ));
    }
    tx.commit().await?;
    Ok(Json(stopped))
}

/// Pause your running timer.
///
/// The time until you resume it is not reading time.
#[utoipa::path(
    post,
    operation_id = "pause_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/{sitting_id}/pause",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("sitting_id" = Uuid, Path, description = "Sitting id"),
    ),
    responses(
        (status = 200, description = "The paused Sitting", body = Sitting),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "It was already stopped (`sitting_stopped`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Already paused (`sitting_paused`), or started over 24 hours ago (`sitting_too_long`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn pause(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
) -> Result<Json<Sitting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let held = own_sitting(&mut tx, user.id, reading, sitting).await?;
    let now = to_minute(state.clock.now());
    unfinished_in_time(&held, now)?;
    if held.paused_at.is_some() {
        return Err(refused(
            ProblemCode::SittingPaused,
            "the timer is already paused",
        ));
    }
    sqlx::query!(
        "INSERT INTO sitting_pauses (id, sitting_id, paused_at) VALUES ($1, $2, $3)",
        Uuid::now_v7(),
        sitting.get(),
        now
    )
    .execute(&mut *tx)
    .await?;
    let paused = written(&mut tx, sitting).await?;
    tx.commit().await?;
    Ok(Json(paused))
}

/// Resume your paused timer.
///
/// The Pause ends now, and is kept.
#[utoipa::path(
    post,
    operation_id = "resume_sitting",
    path = "/me/library/items/{id}/readings/{reading_id}/sittings/{sitting_id}/resume",
    tag = "sittings",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("reading_id" = Uuid, Path, description = "Reading id"),
        ("sitting_id" = Uuid, Path, description = "Sitting id"),
    ),
    responses(
        (status = 200, description = "The running Sitting", body = Sitting),
        (status = 404, description = "No such Sitting of a Reading on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "It was already stopped (`sitting_stopped`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not paused (`sitting_not_paused`), or started over 24 hours ago (`sitting_too_long`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn resume(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, reading, sitting)): Path<(LibraryItemId, ReadingId, SittingId)>,
) -> Result<Json<Sitting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_sitter(&mut tx, user.id).await?;
    lock_own_reading(&mut tx, user.id, item, reading).await?;
    let held = own_sitting(&mut tx, user.id, reading, sitting).await?;
    let now = to_minute(state.clock.now());
    unfinished_in_time(&held, now)?;
    if held.paused_at.is_none() {
        return Err(refused(
            ProblemCode::SittingNotPaused,
            "the timer is not paused",
        ));
    }
    sqlx::query!(
        "UPDATE sitting_pauses SET resumed_at = $2
         WHERE sitting_id = $1 AND resumed_at IS NULL",
        sitting.get(),
        now
    )
    .execute(&mut *tx)
    .await?;
    let resumed = written(&mut tx, sitting).await?;
    tx.commit().await?;
    Ok(Json(resumed))
}

/// A Sitting that can still be paused or resumed at `now`.
fn unfinished_in_time(held: &Sitting, now: OffsetDateTime) -> Result<(), ApiError> {
    if held.ended_at.is_some() {
        return Err(ApiError::SittingStopped);
    }
    if now - held.started_at > LONGEST {
        return Err(refused(
            ProblemCode::SittingTooLong,
            "a Sitting lasts 24 hours at most",
        ));
    }
    Ok(())
}

/// How to stop a timer. A time left out keeps its value; the end is then now.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SittingStop {
    #[serde(default, with = "time::serde::rfc3339::option")]
    started_at: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    ended_at: Option<OffsetDateTime>,
    /// Where you are, in the unit of the Edition's Format, as
    /// `add_progress_entry` takes it. Required while the Reading is in progress.
    #[schema(value_type = Option<i32>)]
    position: Option<i64>,
    /// How long ago the timer stopped, for one confirmed after the press that
    /// stopped it. Ignored with `ended_at`.
    #[schema(value_type = Option<i32>, minimum = 0)]
    ended_seconds_ago: Option<u32>,
}

/// Correct the times of one of your Sittings.
///
/// A time left out keeps its value. A running or paused one takes no end here:
/// it is stopped, so that it says where you are.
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
        (status = 422, description = "Times in the future (`sitting_in_future`), ending before they start (`sitting_backwards`), over 24 hours (`sitting_too_long`), overlapping another Sitting (`sitting_overlap`), cutting into a Pause (`sitting_pause_outside`), an end for an unfinished one, or a bad field", body = Problem, content_type = "application/problem+json"),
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
    if held.ended_at.is_none() && input.ended_at.is_some() {
        return Err(ApiError::Validation(
            "ended_at: a running or paused Sitting is stopped, not corrected".into(),
        ));
    }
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
    let sittings = sitting_query!(
        "WHERE s.reading_id = $1 AND s.user_id = $2
         ORDER BY s.started_at DESC, s.id DESC",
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
    let sittings = sitting_query!(
        "WHERE s.reading_id = $1 AND s.ended_at IS NOT NULL
         ORDER BY s.started_at DESC, s.id DESC",
        reading.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(sittings))
}
