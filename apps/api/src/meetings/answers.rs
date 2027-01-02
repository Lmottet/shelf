//! Answers: who is coming to a Meeting, and everything that says so. No row is
//! no Answer. Every write takes the Meeting's lock, so an Answer can't slip in
//! beside a cancellation or a new start.

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{For, Meeting, MeetingRow, MeetingSummary, add_references, lock_open};
use crate::{
    auth::AuthUser,
    clubs,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{BookClubId, MeetingId, UserId},
    state::AppState,
};

/// A User's reply to a Meeting.
#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Answer {
    Going,
    NotGoing,
}

impl Answer {
    fn of(going: bool) -> Self {
        if going { Self::Going } else { Self::NotGoing }
    }
}

/// How many Users gave each Answer.
#[derive(Default, Serialize, ToSchema)]
pub(crate) struct AnswerCounts {
    going: i64,
    not_going: i64,
    /// Every current User without an Answer, later joiners included.
    no_answer: i64,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Attendee {
    id: Uuid,
    /// Null until they have chosen one.
    display_name: Option<String>,
}

/// One User's place in a Meeting's lists.
#[derive(Serialize, ToSchema)]
pub(crate) struct MeetingAnswer {
    user: Attendee,
    /// Whether an Organiser set this Answer last.
    set_by_admin: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnswerInput {
    going: bool,
}

/// The Meetings as `viewer` sees them in the list, in the order given.
pub(super) async fn summaries(
    db: &mut PgConnection,
    rows: Vec<MeetingRow>,
    viewer: UserId,
) -> Result<Vec<MeetingSummary>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
    // One statement, so the counts and `my_answer` agree.
    let mut tallies: HashMap<Uuid, (AnswerCounts, Option<bool>)> = sqlx::query!(
        r#"SELECT m.id AS "id!",
                  count(*) FILTER (WHERE a.going) AS "going!",
                  count(*) FILTER (WHERE NOT a.going) AS "not_going!",
                  count(*) FILTER (WHERE a.user_id IS NULL) AS "no_answer!",
                  bool_or(a.going) FILTER (WHERE u.id = $2) AS mine
           FROM unnest($1::uuid[]) AS m (id)
           JOIN meetings meeting ON meeting.id = m.id
           CROSS JOIN users u
           LEFT JOIN meeting_answers a ON a.meeting_id = m.id AND a.user_id = u.id
           WHERE a.user_id IS NOT NULL
              OR (u.disabled_at IS NULL
                  AND EXISTS (SELECT 1 FROM book_club_people p
                              WHERE p.club_id = meeting.club_id AND p.user_id = u.id))
           GROUP BY m.id"#,
        &ids,
        viewer.get(),
    )
    .fetch_all(&mut *db)
    .await?
    .into_iter()
    .map(|r| {
        let counts = AnswerCounts {
            going: r.going,
            not_going: r.not_going,
            no_answer: r.no_answer,
        };
        (r.id, (counts, r.mine))
    })
    .collect();
    let organised: HashSet<Uuid> = sqlx::query_scalar!(
        "SELECT club_id FROM book_club_people WHERE user_id = $1 AND organiser",
        viewer.get(),
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    Ok(rows
        .into_iter()
        .map(|row| {
            let (counts, mine) = tallies.remove(&row.id).unwrap_or_default();
            let can_manage = organised.contains(&row.club_id);
            row.summary(counts, mine.map(Answer::of), can_manage)
        })
        .collect())
}

/// The Meeting as `viewer` sees it in detail.
pub(super) async fn detail(
    db: &mut PgConnection,
    row: MeetingRow,
    viewer: &AuthUser,
) -> Result<Meeting, ApiError> {
    let users = sqlx::query!(
        r#"SELECT u.id, u.display_name::text AS display_name,
                  a.going AS "going?", a.set_by_admin AS "set_by_admin?"
           FROM users u
           LEFT JOIN meeting_answers a ON a.user_id = u.id AND a.meeting_id = $1
           WHERE a.user_id IS NOT NULL
              OR (u.disabled_at IS NULL
                  AND EXISTS (SELECT 1 FROM book_club_people p
                              WHERE p.club_id = $2 AND p.user_id = u.id))
           ORDER BY u.display_name, u.id"#,
        row.id,
        row.club_id,
    )
    .fetch_all(&mut *db)
    .await?;
    let (mut going, mut not_going, mut no_answer) = (Vec::new(), Vec::new(), Vec::new());
    let mut mine = None;
    for user in users {
        let answer = user.going.map(Answer::of);
        if user.id == viewer.id.get() {
            mine = answer;
        }
        let list = match answer {
            Some(Answer::Going) => &mut going,
            Some(Answer::NotGoing) => &mut not_going,
            None => &mut no_answer,
        };
        list.push(MeetingAnswer {
            user: Attendee {
                id: user.id,
                display_name: user.display_name,
            },
            set_by_admin: user.set_by_admin.unwrap_or(false),
        });
    }
    let count = |list: &[MeetingAnswer]| i64::try_from(list.len()).unwrap_or(i64::MAX);
    let counts = AnswerCounts {
        going: count(&going),
        not_going: count(&not_going),
        no_answer: count(&no_answer),
    };
    let organiser = clubs::standing(db, BookClubId::from(row.club_id), viewer.id)
        .await?
        .organiser;
    let mut meeting = Meeting {
        summary: row.summary(counts, mine, organiser),
        going,
        not_going,
        no_answer: organiser.then_some(no_answer),
    };
    add_references(db, std::slice::from_mut(&mut meeting.summary)).await?;
    Ok(meeting)
}

/// The Meeting's row, once an Answer to it has been written.
async fn row(db: &mut PgConnection, id: MeetingId) -> Result<MeetingRow, ApiError> {
    super::meeting_query!("SELECT", "FROM meetings WHERE id = $1", id.get())
        .fetch_one(db)
        .await
        .map_err(ApiError::from)
}

/// Writes `going` as `user`'s Answer, or drops the Answer when it is `None`.
async fn write(
    db: &mut PgConnection,
    meeting: MeetingId,
    user: UserId,
    going: Option<bool>,
    set_by_admin: bool,
    state: &AppState,
) -> Result<(), ApiError> {
    match going {
        Some(going) => {
            sqlx::query!(
                "INSERT INTO meeting_answers
                     (meeting_id, user_id, going, set_by_admin, updated_at)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (meeting_id, user_id) DO UPDATE
                 SET going = $3, set_by_admin = $4, updated_at = $5",
                meeting.get(),
                user.get(),
                going,
                set_by_admin,
                state.clock.now(),
            )
            .execute(db)
            .await?
        }
        None => {
            sqlx::query!(
                "DELETE FROM meeting_answers WHERE meeting_id = $1 AND user_id = $2",
                meeting.get(),
                user.get(),
            )
            .execute(db)
            .await?
        }
    };
    Ok(())
}

/// The Users whose Answer to `meeting` is `going`; with `None`, those who have
/// not answered.
pub(super) async fn users_answering(
    db: &PgPool,
    meeting: Uuid,
    going: Option<bool>,
) -> Result<Vec<UserId>, ApiError> {
    let users = sqlx::query_scalar!(
        r#"SELECT u.id AS "id!" FROM users u
         LEFT JOIN meeting_answers a ON a.user_id = u.id AND a.meeting_id = $1
         WHERE a.going IS NOT DISTINCT FROM $2
           AND (a.user_id IS NOT NULL
                OR (u.disabled_at IS NULL
                    AND EXISTS (SELECT 1 FROM book_club_people p
                                JOIN meetings m ON m.club_id = p.club_id
                                WHERE m.id = $1 AND p.user_id = u.id)))"#,
        meeting,
        going,
    )
    .fetch_all(db)
    .await?;
    Ok(users.into_iter().map(Into::into).collect())
}

/// Say whether you are going to a Meeting.
///
/// The Answer can be changed until the Meeting starts, never withdrawn.
#[utoipa::path(
    put,
    path = "/meetings/{id}/answer",
    tag = "meetings",
    operation_id = "answer_meeting",
    params(("id" = Uuid, Path, description = "Meeting id")),
    request_body = AnswerInput,
    responses(
        (status = 200, description = "The Meeting with the Answer in it", body = Meeting),
        (status = 404, description = "No such Meeting", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Meeting has started (`meeting_started`) or is cancelled (`meeting_cancelled`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn answer(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<MeetingId>,
    Json(input): Json<AnswerInput>,
) -> Result<Json<Meeting>, ApiError> {
    let mut tx = state.db.begin().await?;
    let open = lock_open(&mut tx, id, user.id, For::Anyone).await?;
    // Read under the lock: a start moved meanwhile is the one that counts.
    if state.clock.now() >= open.details.starts_at {
        return Err(ApiError::MEETING_STARTED);
    }
    write(&mut tx, id, user.id, Some(input.going), false, &state).await?;
    let row = row(&mut tx, id).await?;
    let meeting = detail(&mut tx, row, &user).await?;
    tx.commit().await?;
    Ok(Json(meeting))
}

/// An Organiser's write of someone else's Answer, at any time.
async fn record(
    organiser: AuthUser,
    state: AppState,
    id: MeetingId,
    user: UserId,
    going: Option<bool>,
) -> Result<Json<Meeting>, ApiError> {
    let mut tx = state.db.begin().await?;
    let open = lock_open(&mut tx, id, organiser.id, For::Organisers).await?;
    // Held, so they can't be removed before the Answer is written. Only for
    // someone in the club, or who answered while they were.
    sqlx::query_scalar!(
        "SELECT u.id FROM users u
         WHERE u.id = $1
           AND (EXISTS (SELECT 1 FROM book_club_people p
                        WHERE p.club_id = $2 AND p.user_id = u.id)
                OR EXISTS (SELECT 1 FROM meeting_answers a
                           WHERE a.meeting_id = $3 AND a.user_id = u.id))
         FOR KEY SHARE OF u",
        user.get(),
        open.club.get(),
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    write(&mut tx, id, user, going, true, &state).await?;
    let row = row(&mut tx, id).await?;
    let meeting = detail(&mut tx, row, &organiser).await?;
    tx.commit().await?;
    Ok(Json(meeting))
}

/// Set a User's Answer.
///
/// Allowed after the start too, to record who came. The User is not told.
#[utoipa::path(
    put,
    path = "/meetings/{id}/answers/{user_id}",
    tag = "meetings",
    operation_id = "set_meeting_answer",
    params(
        ("id" = Uuid, Path, description = "Meeting id"),
        ("user_id" = Uuid, Path, description = "User id"),
    ),
    request_body = AnswerInput,
    responses(
        (status = 200, description = "The Meeting with the Answer in it", body = Meeting),
        (status = 403, description = "Not an Organiser of its club, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Meeting or User", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Meeting is cancelled (`meeting_cancelled`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set(
    organiser: AuthUser,
    State(state): State<AppState>,
    Path((id, user)): Path<(MeetingId, UserId)>,
    Json(input): Json<AnswerInput>,
) -> Result<Json<Meeting>, ApiError> {
    record(organiser, state, id, user, Some(input.going)).await
}

/// Clear a User's Answer.
///
/// They count as not having answered. Allowed after the start too.
#[utoipa::path(
    delete,
    path = "/meetings/{id}/answers/{user_id}",
    tag = "meetings",
    operation_id = "clear_meeting_answer",
    params(
        ("id" = Uuid, Path, description = "Meeting id"),
        ("user_id" = Uuid, Path, description = "User id"),
    ),
    responses(
        (status = 200, description = "The Meeting without the Answer", body = Meeting),
        (status = 403, description = "Not an Organiser of its club, or a cookie-authenticated call without the web Origin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Meeting or User", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Meeting is cancelled (`meeting_cancelled`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn clear(
    organiser: AuthUser,
    State(state): State<AppState>,
    Path((id, user)): Path<(MeetingId, UserId)>,
) -> Result<Json<Meeting>, ApiError> {
    record(organiser, state, id, user, None).await
}
