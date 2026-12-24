//! Meetings of the book club: every User reads them, Admins write them (in
//! [`write`]). The server keeps instants only, never a time zone.

mod input;
mod references;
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
}

/// A row of `meetings`, as far as it is read.
struct MeetingRow {
    id: Uuid,
    starts_at: OffsetDateTime,
    ends_at: Option<OffsetDateTime>,
    place: Option<String>,
    link: Option<String>,
    description: Option<String>,
    cancelled_at: Option<OffsetDateTime>,
}

/// One Meeting in detail.
#[derive(Serialize, ToSchema)]
pub(crate) struct Meeting {
    #[serde(flatten)]
    summary: MeetingSummary,
}

/// What is read of these Meetings, in their order.
async fn summaries(db: &PgPool, rows: Vec<MeetingRow>) -> Result<Vec<MeetingSummary>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    let mut references = references::of_meetings(db, &ids).await?;
    let summaries = rows.into_iter().map(|row| MeetingSummary {
        id: row.id,
        starts_at: row.starts_at,
        ends_at: row.ends_at,
        place: row.place,
        link: row.link,
        description: row.description,
        references: references.remove(&row.id).unwrap_or_default(),
        cancelled_at: row.cancelled_at,
    });
    Ok(summaries.collect())
}

/// One Meeting in detail, from its row.
async fn detail(db: &PgPool, row: MeetingRow) -> Result<Json<Meeting>, ApiError> {
    let summary = summaries(db, vec![row]).await?.pop();
    let summary = summary.ok_or(ApiError::NotFound)?;
    Ok(Json(Meeting { summary }))
}

/// `query_as!(MeetingRow, ..)` with the columns filled in between `$before`
/// and `$after`: the one place that maps the table to what is read.
macro_rules! meeting_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            MeetingRow,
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
    _: AuthUser,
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
    Ok(Json(summaries(&state.db, meetings).await?))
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
    _: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
) -> Result<Json<Meeting>, ApiError> {
    let row = meeting_query!("SELECT", "FROM meetings WHERE id = $1", id.get())
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)?;
    detail(&state.db, row).await
}
