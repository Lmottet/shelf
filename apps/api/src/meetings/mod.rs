//! Meetings of the Book clubs: a club's Users read them, its Organisers write
//! them (in [`write`]). The server keeps instants only, never a time zone.

pub(crate) mod answers;
mod dates;
mod input;
pub(crate) mod notifications;
pub(crate) mod posts;
pub(crate) mod references;
mod schedule;
pub(crate) mod write;

use axum::extract::State;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use self::{input::Details, references::MeetingReference};
use crate::clock;
use crate::{
    auth::AuthUser,
    clubs,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{BookClubId, MeetingId, UserId},
    state::AppState,
};

/// A Meeting's own columns.
pub(crate) struct MeetingRow {
    id: Uuid,
    club_id: Uuid,
    club_name: String,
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
        can_manage: bool,
        now: OffsetDateTime,
    ) -> MeetingSummary {
        MeetingSummary {
            has_started: now >= self.starts_at,
            is_over: is_over(self.starts_at, self.ends_at, now),
            id: self.id,
            club: MeetingClub {
                id: self.club_id,
                name: self.club_name,
            },
            can_manage,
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

/// A Meeting lasts until it ends or, with no end time, until the end of that
/// day in Paris.
fn is_over(
    starts_at: OffsetDateTime,
    ends_at: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> bool {
    match ends_at {
        Some(ends_at) => now >= ends_at,
        None => clock::in_paris(now).date() > clock::in_paris(starts_at).date(),
    }
}

/// The Book club a Meeting is for.
#[derive(Serialize, ToSchema)]
pub(crate) struct MeetingClub {
    id: Uuid,
    name: String,
}

/// A Meeting as the list shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct MeetingSummary {
    id: Uuid,
    club: MeetingClub,
    /// Whether you organise its club, and so may write it.
    can_manage: bool,
    #[serde(with = "time::serde::rfc3339")]
    starts_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    ends_at: Option<OffsetDateTime>,
    /// It has started, which freezes your own Answer.
    has_started: bool,
    /// It is past: it has ended or, with no end time, its day in Paris is over.
    is_over: bool,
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
    /// Users without an Answer, for an Organiser of its club only.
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
    club: BookClubId,
    details: Details,
    schedule_set_at: OffsetDateTime,
    changed: Changed,
}

/// Who a write to a Meeting is for: anyone in its club, or its Organisers.
#[derive(Clone, Copy)]
enum For {
    Anyone,
    Organisers,
}

/// 404 for a club the User is not in, and 403 where only its Organisers may.
async fn require(
    db: &mut PgConnection,
    club: BookClubId,
    user: UserId,
    who: For,
) -> Result<(), ApiError> {
    let standing = clubs::standing(db, club, user).await?;
    match who {
        _ if !standing.joined => Err(ApiError::NotFound),
        For::Organisers if !standing.organiser => Err(ApiError::Forbidden),
        _ => Ok(()),
    }
}

/// Lock the Meeting until the transaction ends, and check the User may write
/// it. A cancellation is final.
async fn lock_open(
    db: &mut PgConnection,
    id: MeetingId,
    user: UserId,
    who: For,
) -> Result<Open, ApiError> {
    let row = sqlx::query!(
        r#"SELECT club_id AS "club_id!", starts_at, ends_at, place, link, description,
                  cancelled_at, schedule_set_at, changed_at, changed_start, changed_place,
                  changed_link
           FROM meetings WHERE id = $1 AND club_id IS NOT NULL FOR UPDATE"#,
        id.get(),
    )
    .fetch_optional(&mut *db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let club = BookClubId::from(row.club_id);
    require(db, club, user, who).await?;
    if row.cancelled_at.is_some() {
        return Err(ApiError::MEETING_CANCELLED);
    }
    Ok(Open {
        club,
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

/// Fill in the cards of these Meetings.
async fn add_references(
    db: &mut sqlx::PgConnection,
    meetings: &mut [MeetingSummary],
) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = meetings.iter().map(|m| m.id).collect();
    let mut references = references::of_meetings(db, &ids).await?;
    for meeting in meetings {
        meeting.references = references.remove(&meeting.id).unwrap_or_default();
    }
    Ok(())
}

/// `query_as!(MeetingRow, ..)` with the columns filled in between `$before`
/// and `$after`: the one place that maps the table to what is read.
macro_rules! meeting_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            $crate::meetings::MeetingRow,
            $before
                + r#" id, club_id AS "club_id!",
                      (SELECT b.name FROM book_clubs b WHERE b.id = club_id) AS "club_name!",
                      starts_at, ends_at, place, link, description, cancelled_at "#
                + $after,
            $($arg),*
        )
    };
}
pub(crate) use meeting_query;

/// List the Meetings of your Book clubs.
///
/// Upcoming ones (not started yet) soonest first, then past ones newest first.
/// Cancelled Meetings keep their place.
#[utoipa::path(
    get,
    path = "/meetings",
    tag = "meetings",
    operation_id = "list_meetings",
    responses(
        (status = 200, description = "The Meetings of your Book clubs", body = Vec<MeetingSummary>),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<MeetingSummary>>, ApiError> {
    let meetings = meeting_query!(
        "SELECT",
        "FROM meetings
         WHERE EXISTS (SELECT 1 FROM book_club_people p
                       WHERE p.club_id = meetings.club_id AND p.user_id = $2)
         ORDER BY starts_at > $1 DESC, CASE WHEN starts_at > $1 THEN starts_at END,
                  starts_at DESC, id",
        state.clock.now(),
        user.id.get(),
    )
    .fetch_all(&state.db)
    .await?;
    let mut db = state.db.acquire().await?;
    let mut meetings = answers::summaries(&mut db, meetings, user.id, state.clock.now()).await?;
    add_references(&mut db, &mut meetings).await?;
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
    let row = meeting_query!(
        "SELECT",
        "FROM meetings
         WHERE id = $1 AND EXISTS (SELECT 1 FROM book_club_people p
                                   WHERE p.club_id = meetings.club_id AND p.user_id = $2)",
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let mut db = state.db.acquire().await?;
    Ok(Json(
        answers::detail(&mut db, row, &user, state.clock.now()).await?,
    ))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::is_over;

    #[test]
    fn a_meeting_is_over_at_its_end_else_when_its_day_in_paris_is() {
        // 19:00 in Paris, ending at 21:00.
        let starts = datetime!(2031-03-05 18:00 UTC);
        let ends = Some(datetime!(2031-03-05 20:00 UTC));
        for (now, timed, open_ended) in [
            (datetime!(2031-03-05 19:59:59 UTC), false, false),
            (datetime!(2031-03-05 20:00 UTC), true, false),
            // The last second of the day in Paris, then midnight there.
            (datetime!(2031-03-05 22:59:59 UTC), true, false),
            (datetime!(2031-03-05 23:00 UTC), true, true),
        ] {
            assert_eq!(is_over(starts, ends, now), timed, "{now}");
            assert_eq!(is_over(starts, None, now), open_ended, "{now}");
        }
    }
}
