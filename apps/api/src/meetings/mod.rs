//! Meetings of the book club: every User reads them, Admins write them (in
//! [`write`]). The server keeps instants only, never a time zone.

pub(crate) mod answers;
mod input;
pub(crate) mod notifications;
pub(crate) mod references;
pub(crate) mod write;

use axum::extract::State;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::{input::Details, references::MeetingReference};
use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::MeetingId,
    state::AppState,
};

/// A Meeting's own columns.
pub(crate) struct MeetingRow {
    id: Uuid,
    starts_at: OffsetDateTime,
    ends_at: Option<OffsetDateTime>,
    place: Option<String>,
    link: Option<String>,
    description: Option<String>,
    cancelled_at: Option<OffsetDateTime>,
}

impl MeetingRow {
    fn summary(
        self,
        counts: answers::AnswerCounts,
        my_answer: Option<answers::Answer>,
    ) -> MeetingSummary {
        MeetingSummary {
            id: self.id,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            place: self.place,
            link: self.link,
            description: self.description,
            references: Vec::new(),
            cancelled_at: self.cancelled_at,
            counts,
            my_answer,
        }
    }
}

/// A Meeting as the list shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct MeetingSummary {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    ends_at: Option<OffsetDateTime>,
    /// Where people meet, as free text.
    place: Option<String>,
    /// Where to join online: an `http` or `https` URL.
    link: Option<String>,
    description: Option<String>,
    /// The books it discusses, in order.
    references: Vec<MeetingReference>,
    /// Set once the Meeting is called off, for good.
    #[serde(with = "time::serde::rfc3339::option")]
    cancelled_at: Option<OffsetDateTime>,
    counts: answers::AnswerCounts,
    /// The caller's own Answer; null when they have not given one.
    my_answer: Option<answers::Answer>,
}

/// One Meeting in detail.
#[derive(Serialize, ToSchema)]
pub(crate) struct Meeting {
    #[serde(flatten)]
    summary: MeetingSummary,
    going: Vec<answers::MeetingAnswer>,
    not_going: Vec<answers::MeetingAnswer>,
    /// Users without an Answer, for an Admin only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    no_answer: Option<Vec<answers::MeetingAnswer>>,
}

/// The last change of a start, a place or a link.
#[derive(Clone, Copy)]
struct Changed {
    at: Option<OffsetDateTime>,
    start: bool,
    place: bool,
    link: bool,
}

/// A Meeting that may still be written to.
struct Open {
    details: Details,
    schedule_set_at: OffsetDateTime,
    changed: Changed,
}

/// Lock the Meeting until the transaction ends. A cancellation is final.
async fn lock_open(db: &mut PgConnection, id: MeetingId) -> Result<Open, ApiError> {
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

/// Fill in the cards of these Meetings. They are read from the pool, so a
/// writer commits first.
async fn add_references(db: &PgPool, meetings: &mut [MeetingSummary]) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = meetings.iter().map(|m| m.id).collect();
    let mut references = references::of_meetings(db, &ids).await?;
    for meeting in meetings {
        meeting.references = references.remove(&meeting.id).unwrap_or_default();
    }
    Ok(())
}

/// A Meeting whose cards are still to be read: the only way to answer with it
/// is to read them.
struct Unreferenced(Meeting);

impl Unreferenced {
    async fn with_references(self, db: &PgPool) -> Result<Json<Meeting>, ApiError> {
        let mut meeting = self.0;
        add_references(db, std::slice::from_mut(&mut meeting.summary)).await?;
        Ok(Json(meeting))
    }
}

/// `query_as!(MeetingRow, ..)` with the columns filled in between `$before`
/// and `$after`: the one place that maps the table to what is read.
macro_rules! meeting_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            $crate::meetings::MeetingRow,
            $before
                + " id, starts_at, ends_at, place, link, description, cancelled_at "
                + $after,
            $($arg),*
        )
    };
}
pub(crate) use meeting_query;

/// List every Meeting.
///
/// Upcoming ones (not started yet) soonest first, then past ones newest first.
/// Cancelled Meetings keep their place.
#[utoipa::path(
    get,
    path = "/meetings",
    tag = "meetings",
    operation_id = "list_meetings",
    responses(
        (status = 200, description = "Every Meeting", body = Vec<MeetingSummary>),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<MeetingSummary>>, ApiError> {
    let meetings = meeting_query!(
        "SELECT",
        "FROM meetings
         ORDER BY starts_at > $1 DESC, CASE WHEN starts_at > $1 THEN starts_at END,
                  starts_at DESC, id",
        state.clock.now(),
    )
    .fetch_all(&state.db)
    .await?;
    let mut db = state.db.acquire().await?;
    let mut meetings = answers::summaries(&mut db, meetings, user.id).await?;
    // Before the cards ask the pool for another connection.
    drop(db);
    add_references(&state.db, &mut meetings).await?;
    Ok(Json(meetings))
}

/// Read one Meeting.
///
/// A cancelled one reads too, with `cancelled_at`.
#[utoipa::path(
    get,
    path = "/meetings/{id}",
    tag = "meetings",
    operation_id = "get_meeting",
    params(("id" = Uuid, Path, description = "Meeting id")),
    responses(
        (status = 200, description = "The Meeting", body = Meeting),
        (status = 404, description = "No such Meeting", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
) -> Result<Json<Meeting>, ApiError> {
    let row = meeting_query!("SELECT", "FROM meetings WHERE id = $1", id.get())
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let mut db = state.db.acquire().await?;
    let meeting = answers::detail(&mut db, row, &user).await?;
    // Before the cards ask the pool for another connection.
    drop(db);
    meeting.with_references(&state.db).await
}
