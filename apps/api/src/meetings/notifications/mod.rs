//! Which pushes are due for which Meetings, to whom, and their claims.
//! Everything is computed when the timer runs; only the claims are stored.
//!
//! A new kind is a line in [`plan`], an arm in [`Kind::is_timed`] and in
//! [`recipients_of`], its words and channel in [`wording`], and a migration
//! that lets `meeting_push_claims.kind` hold it.

mod wording;

pub(super) use wording::french_when;

use std::collections::HashSet;

use serde::Serialize;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{answers, references};
use crate::{clock, error::ApiError, ids::UserId, push, state::AppState};

/// How many days before the start, in Paris, those yet to answer are asked.
const ANSWER_REQUEST_DAYS: [i64; 3] = [7, 3, 1];
const REMINDER_DAYS: i64 = 1;
/// The Paris hour of the Answer requests and the Reminder.
const EVENING: i8 = 20;
/// An Answer request this close to the announcement says nothing new.
const AFTER_ANNOUNCEMENT: Duration = Duration::hours(24);
/// Answer requests and Reminders are planned only for Meetings this close,
/// which is more than the earliest of them needs.
const TIMED_WINDOW: Duration = Duration::days(8);

/// Which push of a Meeting a claim is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum Kind {
    Announced,
    Changed,
    Cancelled,
    AnswerRequest,
    Reminder,
}

impl Kind {
    /// Planned from the start, rather than from something an Admin did.
    fn is_timed(self) -> bool {
        match self {
            Kind::AnswerRequest | Kind::Reminder => true,
            Kind::Announced | Kind::Changed | Kind::Cancelled => false,
        }
    }
}

/// A Meeting that has not started, as the schedule reads it.
struct Scheduled {
    id: Uuid,
    starts_at: OffsetDateTime,
    place: Option<String>,
    link: Option<String>,
    /// Null once that User is removed.
    created_by: Option<UserId>,
    created_at: OffsetDateTime,
    /// When the current start was set.
    schedule_set_at: OffsetDateTime,
    /// The last change of the start, the place or the link, and which of them
    /// it and those just before it touched.
    changed_at: Option<OffsetDateTime>,
    changed_start: bool,
    changed_place: bool,
    changed_link: bool,
    cancelled_at: Option<OffsetDateTime>,
}

/// One push: its claim's key, with the Meeting.
#[derive(Clone, Copy)]
struct Planned {
    kind: Kind,
    at: OffsetDateTime,
}

/// 20:00 in Paris, `days` before the Paris date of the start.
fn evening_before(meeting: &Scheduled, days: i64) -> Option<OffsetDateTime> {
    let date = clock::in_paris(meeting.starts_at).date();
    clock::paris_at(date.checked_sub(Duration::days(days))?, EVENING)
}

/// The Answer requests and the Reminder of the current start. One whose time had
/// passed when the start was set is not planned.
fn timed(meeting: &Scheduled) -> impl Iterator<Item = Planned> {
    let at = |kind, days| {
        Some(Planned {
            kind,
            at: evening_before(meeting, days)?,
        })
    };
    let requests = ANSWER_REQUEST_DAYS
        .into_iter()
        .filter_map(move |days| at(Kind::AnswerRequest, days))
        // A reschedule keeps the announcement's instant.
        .filter(|p| p.at - meeting.created_at >= AFTER_ANNOUNCEMENT);
    requests
        .chain(at(Kind::Reminder, REMINDER_DAYS))
        .filter(|p| p.at > meeting.schedule_set_at)
}

/// Every push the Meeting plans at `now`, sent or not.
fn plan(meeting: &Scheduled, now: OffsetDateTime) -> Vec<Planned> {
    let mut planned = vec![Planned {
        kind: Kind::Announced,
        at: meeting.created_at,
    }];
    let events = [
        (Kind::Changed, meeting.changed_at),
        (Kind::Cancelled, meeting.cancelled_at),
    ];
    planned.extend(
        events
            .into_iter()
            .filter_map(|(kind, at)| Some(Planned { kind, at: at? })),
    );
    if meeting.starts_at - now <= TIMED_WINDOW {
        planned.extend(timed(meeting));
    }
    // A cancelled Meeting says nothing but that it is cancelled.
    if meeting.cancelled_at.is_some() {
        planned.retain(|p| p.kind == Kind::Cancelled);
    }
    // Once the Meeting has started, a push is dropped.
    planned.retain(|p| p.at < meeting.starts_at);
    planned
}

/// Send what is due at `Clock`'s now. The earliest planned time still to come,
/// and never a past one: a push whose claim was released is left to the next
/// wake or hourly tick.
///
/// With push unconfigured the database is not read: nothing is claimed, so it
/// is all still due once push is on.
pub(crate) async fn run_due(state: &AppState) -> Option<OffsetDateTime> {
    state.push.as_ref()?;
    // One instant for the whole run: what comes due while it sends is after
    // it, so it is returned and not forgotten.
    let now = state.clock.now();
    let (meetings, claimed) = match read(state, now).await {
        Ok(read) => read,
        Err(error) => {
            tracing::error!(%error, "cannot read the Meetings to push");
            return None;
        }
    };
    let mut next: Option<OffsetDateTime> = None;
    for meeting in &meetings {
        let planned = plan(meeting, now);
        for &push in &planned {
            if claimed.contains(&(meeting.id, push.kind, push.at)) {
                continue;
            }
            if push.at > now {
                next = Some(next.map_or(push.at, |next| next.min(push.at)));
                continue;
            }
            // Of several of a kind due at once, after an outage say, only the
            // latest is sent: the others are claimed, and that is all.
            let superseded = planned
                .iter()
                .any(|p| p.kind == push.kind && p.at > push.at && p.at <= now);
            let done = if superseded {
                claim(state, meeting, push).await.map(|_| ())
            } else {
                deliver(state, meeting, push).await
            };
            if let Err(error) = done {
                tracing::error!(%error, meeting_id = %meeting.id, kind = ?push.kind, "push failed");
            }
        }
    }
    next
}

/// The Meetings that have not started, and their claims.
async fn read(
    state: &AppState,
    now: OffsetDateTime,
) -> Result<(Vec<Scheduled>, HashSet<(Uuid, Kind, OffsetDateTime)>), ApiError> {
    let meetings = sqlx::query!(
        "SELECT id, starts_at, place, link, created_by, created_at, schedule_set_at, changed_at,
                changed_start, changed_place, changed_link, cancelled_at
         FROM meetings WHERE starts_at > $1 ORDER BY starts_at, id",
        now,
    )
    .fetch_all(&state.db)
    .await?;
    let meetings: Vec<_> = meetings
        .into_iter()
        .map(|m| Scheduled {
            id: m.id,
            starts_at: m.starts_at,
            place: m.place,
            link: m.link,
            created_by: m.created_by.map(Into::into),
            created_at: m.created_at,
            schedule_set_at: m.schedule_set_at,
            changed_at: m.changed_at,
            changed_start: m.changed_start,
            changed_place: m.changed_place,
            changed_link: m.changed_link,
            cancelled_at: m.cancelled_at,
        })
        .collect();
    let ids: Vec<_> = meetings.iter().map(|m| m.id).collect();
    let claims = sqlx::query!(
        r#"SELECT meeting_id, kind AS "kind: Kind", planned_at
           FROM meeting_push_claims WHERE meeting_id = ANY($1)"#,
        &ids,
    )
    .fetch_all(&state.db)
    .await?;
    let claims = claims
        .into_iter()
        .map(|c| (c.meeting_id, c.kind, c.planned_at))
        .collect();
    Ok((meetings, claims))
}

/// Claim, then send: only who takes the claim sends, and no transaction is
/// held meanwhile. A claim of which Expo took nothing is given back, and so is
/// that of an event no phone could be told of. An Answer request or a Reminder
/// is for its evening only, so that one is kept.
async fn deliver(state: &AppState, meeting: &Scheduled, push: Planned) -> Result<(), ApiError> {
    let Some(meeting) = claim(state, meeting, push).await? else {
        return Ok(());
    };
    let meeting = &meeting;
    let sent = async {
        let users = recipients_of(state, meeting, push.kind).await?;
        let subjects = references::subjects(&state.db, meeting.id).await?;
        let subject = subjects.first().map(String::as_str);
        let message = wording::message(meeting, push.kind, subject);
        push::send(state, &users, &message).await
    }
    .await;
    let keep = match sent {
        Ok(push::Sent::Done) => true,
        Ok(push::Sent::NoPhone) => push.kind.is_timed(),
        Ok(push::Sent::Nothing) | Err(_) => false,
    };
    if !keep {
        release(state, meeting.id, push).await?;
    }
    sent.map(|_| ())
}

/// Take the claim; None when this process did not. The Meeting is checked
/// again, as an Admin may have cancelled, moved or deleted it since it was
/// read: a timed push is for the start it was planned from.
///
/// The Meeting comes back with its start, place and link as they are now, which
/// is what the push says. What changed stays as read: a later edit has its own
/// push, and replaces the flags.
async fn claim(
    state: &AppState,
    meeting: &Scheduled,
    push: Planned,
) -> Result<Option<Scheduled>, ApiError> {
    let taken = sqlx::query!(
        "WITH taken AS (
             INSERT INTO meeting_push_claims (meeting_id, kind, planned_at, claimed_at)
             SELECT id, $2, $3, $4 FROM meetings
             WHERE id = $1 AND starts_at > $4 AND (cancelled_at IS NULL OR $2 = 'cancelled')
               AND (NOT $5 OR schedule_set_at = $6)
             ON CONFLICT DO NOTHING
             RETURNING meeting_id
         )
         SELECT m.starts_at, m.place, m.link
         FROM meetings m JOIN taken t ON t.meeting_id = m.id",
        meeting.id,
        push.kind as Kind,
        push.at,
        state.clock.now(),
        push.kind.is_timed(),
        meeting.schedule_set_at,
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(taken.map(|now| Scheduled {
        starts_at: now.starts_at,
        place: now.place,
        link: now.link,
        ..*meeting
    }))
}

async fn release(state: &AppState, meeting: Uuid, push: Planned) -> Result<(), ApiError> {
    sqlx::query!(
        "DELETE FROM meeting_push_claims
         WHERE meeting_id = $1 AND kind = $2 AND planned_at = $3",
        meeting,
        push.kind as Kind,
        push.at,
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

/// Who a push is for, decided when it is sent.
async fn recipients_of(
    state: &AppState,
    meeting: &Scheduled,
    kind: Kind,
) -> Result<Vec<UserId>, ApiError> {
    let skipped = match kind {
        // The Admin who announced it knows.
        Kind::Announced => meeting.created_by.map(UserId::get),
        Kind::Changed | Kind::Cancelled => None,
        Kind::AnswerRequest => return answers::users_answering(&state.db, meeting.id, None).await,
        Kind::Reminder => {
            return answers::users_answering(&state.db, meeting.id, Some(true)).await;
        }
    };
    let users = sqlx::query_scalar!("SELECT id FROM users WHERE id IS DISTINCT FROM $1", skipped,)
        .fetch_all(&state.db)
        .await?;
    Ok(users.into_iter().map(Into::into).collect())
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn the_evening_is_counted_from_the_paris_date_across_a_dst_change() {
        for (starts_at, days, evening) in [
            // Already 15 March in Paris.
            (
                datetime!(2030-03-14 23:30 UTC),
                1,
                datetime!(2030-03-14 19:00 UTC),
            ),
            // The clocks go back on 27 October.
            (
                datetime!(2030-10-29 18:00 UTC),
                3,
                datetime!(2030-10-26 18:00 UTC),
            ),
            (
                datetime!(2030-10-29 18:00 UTC),
                1,
                datetime!(2030-10-28 19:00 UTC),
            ),
        ] {
            let meeting = Scheduled {
                id: Uuid::nil(),
                starts_at,
                place: None,
                link: None,
                created_by: None,
                created_at: starts_at,
                schedule_set_at: starts_at,
                changed_at: None,
                changed_start: false,
                changed_place: false,
                changed_link: false,
                cancelled_at: None,
            };
            assert_eq!(evening_before(&meeting, days), Some(evening));
        }
    }
}
