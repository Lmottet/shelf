//! Meetings of the book club: every User reads them, Admins write them (in
//! [`write`]). The server keeps instants only, never a time zone.

pub(crate) mod answers;
mod input;
pub(crate) mod notifications;
pub(crate) mod references;
pub(crate) mod write;

use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::references::MeetingReference;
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
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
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
