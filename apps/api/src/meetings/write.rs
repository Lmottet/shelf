//! The Admin's writes. An edit or a cancellation locks the Meeting's row, so
//! what it compares with is what it replaces. The notification columns are
//! kept here: `schedule_set_at`, and `changed_at` with what it touched.

use axum::{extract::State, http::StatusCode};
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};

use super::{
    Meeting, answers,
    input::{Details, MeetingChanges, NewMeeting},
    meeting_query,
    references::References,
};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Patch, Path},
    ids::MeetingId,
    state::AppState,
};

/// Changes closer than this are told together.
const ACCUMULATION: Duration = Duration::minutes(5);

/// The last change of a start, a place or a link.
#[derive(Clone, Copy)]
struct Changed {
    at: Option<OffsetDateTime>,
    start: bool,
    place: bool,
    link: bool,
}

impl Changed {
    /// The record once `old` becomes `new` at `now`.
    fn after(self, old: &Details, new: &Details, now: OffsetDateTime) -> Self {
        let start = old.starts_at != new.starts_at;
        let place = old.place != new.place;
        let link = old.link != new.link;
        if !(start || place || link) {
            return self;
        }
        let recent = self.at.is_some_and(|at| now - at < ACCUMULATION);
        Self {
            at: Some(now),
            start: start || (recent && self.start),
            place: place || (recent && self.place),
            link: link || (recent && self.link),
        }
    }
}

/// A Meeting that may still be written to.
pub(super) struct Open {
    pub(super) details: Details,
    schedule_set_at: OffsetDateTime,
    changed: Changed,
}

/// Lock the Meeting until the transaction ends. A cancellation is final.
pub(super) async fn lock_open(db: &mut PgConnection, id: MeetingId) -> Result<Open, ApiError> {
    let row = sqlx::query!(
        "SELECT starts_at, ends_at, place, link, description, cancelled_at, schedule_set_at,
                changed_at, changed_start, changed_place, changed_link
         FROM meetings WHERE id = $1 FOR UPDATE",
        id.get(),
    )
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    if row.cancelled_at.is_some() {
        return Err(ApiError::MeetingCancelled);
    }
    Ok(Open {
        details: Details {
            starts_at: row.starts_at,
            ends_at: row.ends_at,
            place: row.place,
            link: row.link,
            description: row.description,
        },
        schedule_set_at: row.schedule_set_at,
        changed: Changed {
            at: row.changed_at,
            start: row.changed_start,
            place: row.changed_place,
            link: row.changed_link,
        },
    })
}

/// Announce a Meeting.
///
/// Any start is accepted, past included, so a gathering can be recorded after
/// the fact. Text is trimmed. References point at shared Editions and Series.
#[utoipa::path(
    post,
    path = "/meetings",
    tag = "meetings",
    operation_id = "create_meeting",
    request_body = NewMeeting,
    responses(
        (status = 201, description = "The new Meeting", body = Meeting),
        (status = 422, description = "An end not after the start, a text blank or too long, a link that is not http(s), more than 10 References, or one that is not in the shared catalogue (`reference_not_found`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    admin: AdminUser,
    State(state): State<AppState>,
    Json(mut input): Json<NewMeeting>,
) -> Result<(StatusCode, Json<Meeting>), ApiError> {
    let references = References::checked(input.references.take().unwrap_or_default())?;
    let details = input.checked()?;
    let mut tx = state.db.begin().await?;
    references.hold_targets(&mut tx).await?;
    let row = meeting_query!(
        "INSERT INTO meetings
             (id, starts_at, ends_at, place, link, description, created_by, created_at,
              schedule_set_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, $8)
         RETURNING",
        "",
        MeetingId::new().get(),
        details.starts_at,
        details.ends_at,
        details.place,
        details.link,
        details.description,
        admin.0.id.get(),
        state.clock.now(),
    )
    .fetch_one(&mut *tx)
    .await?;
    references.replace(&mut tx, row.id).await?;
    let meeting = answers::detail(&mut tx, row, &admin.0).await?;
    tx.commit().await?;
    state.timer_wake.notify_one();
    Ok((
        StatusCode::CREATED,
        meeting.with_references(&state.db).await?,
    ))
}

/// Change a Meeting.
///
/// An absent field is kept and `null` clears an optional one. Allowed after the
/// start, never on a cancelled Meeting.
#[utoipa::path(
    patch,
    path = "/meetings/{id}",
    tag = "meetings",
    operation_id = "update_meeting",
    params(("id" = Uuid, Path, description = "Meeting id")),
    request_body = MeetingChanges,
    responses(
        (status = 200, description = "The Meeting as it now is", body = Meeting),
        (status = 404, description = "No such Meeting", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Meeting is cancelled (`meeting_cancelled`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "An end not after the start, a text blank or too long, a link that is not http(s), a cleared start, more than 10 References, or one that is not in the shared catalogue (`reference_not_found`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
    Json(mut input): Json<MeetingChanges>,
) -> Result<Json<Meeting>, ApiError> {
    let references = match std::mem::take(&mut input.references) {
        Patch::Keep => None,
        Patch::Clear => Some(References::checked(Vec::new())?),
        Patch::Set(sent) => Some(References::checked(sent)?),
    };
    let mut tx = state.db.begin().await?;
    // Held before the Meeting, which is still told first if it takes no write.
    let held = match &references {
        Some(references) => references.hold_targets(&mut tx).await,
        None => Ok(()),
    };
    let open = lock_open(&mut tx, id).await?;
    held?;
    let new = input.applied_to(&open.details)?;
    // Read under the lock, so edits are recorded in the order they are made.
    let now = state.clock.now();
    let changed = open.changed.after(&open.details, &new, now);
    let schedule_set_at = if new.starts_at == open.details.starts_at {
        open.schedule_set_at
    } else {
        now
    };
    let row = meeting_query!(
        "UPDATE meetings
         SET starts_at = $2, ends_at = $3, place = $4, link = $5, description = $6,
             schedule_set_at = $7, changed_at = $8, changed_start = $9, changed_place = $10,
             changed_link = $11, updated_at = $12
         WHERE id = $1
         RETURNING",
        "",
        id.get(),
        new.starts_at,
        new.ends_at,
        new.place,
        new.link,
        new.description,
        schedule_set_at,
        changed.at,
        changed.start,
        changed.place,
        changed.link,
        now,
    )
    .fetch_one(&mut *tx)
    .await?;
    if let Some(references) = references {
        references.replace(&mut tx, row.id).await?;
    }
    let meeting = answers::detail(&mut tx, row, &admin.0).await?;
    tx.commit().await?;
    // Only a start, a place or a link is told.
    if changed.at != open.changed.at {
        state.timer_wake.notify_one();
    }
    meeting.with_references(&state.db).await
}

/// Call a Meeting off.
///
/// It stays in the history, marked as cancelled. This cannot be undone.
#[utoipa::path(
    post,
    path = "/meetings/{id}/cancel",
    tag = "meetings",
    operation_id = "cancel_meeting",
    params(("id" = Uuid, Path, description = "Meeting id")),
    responses(
        (status = 200, description = "The cancelled Meeting", body = Meeting),
        (status = 404, description = "No such Meeting", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already cancelled (`meeting_cancelled`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn cancel(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
) -> Result<Json<Meeting>, ApiError> {
    let mut tx = state.db.begin().await?;
    lock_open(&mut tx, id).await?;
    let row = meeting_query!(
        "UPDATE meetings SET cancelled_at = $2, updated_at = $2 WHERE id = $1 RETURNING",
        "",
        id.get(),
        state.clock.now(),
    )
    .fetch_one(&mut *tx)
    .await?;
    let meeting = answers::detail(&mut tx, row, &admin.0).await?;
    tx.commit().await?;
    state.timer_wake.notify_one();
    meeting.with_references(&state.db).await
}

/// Delete a Meeting created by mistake.
///
/// It leaves no trace.
#[utoipa::path(
    delete,
    path = "/meetings/{id}",
    tag = "meetings",
    operation_id = "delete_meeting",
    params(("id" = Uuid, Path, description = "Meeting id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No such Meeting", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
) -> Result<StatusCode, ApiError> {
    let deleted = sqlx::query!("DELETE FROM meetings WHERE id = $1", id.get())
        .execute(&state.db)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(ApiError::NotFound);
    }
    state.timer_wake.notify_one();
    Ok(StatusCode::NO_CONTENT)
}
