//! Meeting posts: which are due, in which Guilds, and their claims. Everything
//! is computed when the timer runs; only the claims are stored.
//!
//! A new kind is a variant of [`Kind`], a line in [`plan`], its words in
//! [`wording`] and a migration that lets `meeting_post_claims.kind` hold it.

mod wording;

use std::collections::HashSet;

use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use twilight_model::id::{Id, marker::GuildMarker};
use uuid::Uuid;

use super::{answers, references, schedule};
use crate::{
    discord::posts::{self, NotPosted},
    error::ApiError,
    state::AppState,
};

/// Which post of a Meeting a claim is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Announced,
    Changed,
    Cancelled,
    Reminder,
}

impl Kind {
    /// As `meeting_post_claims.kind` holds it.
    fn as_str(self) -> &'static str {
        match self {
            Kind::Announced => "announced",
            Kind::Changed => "changed",
            Kind::Cancelled => "cancelled",
            Kind::Reminder => "reminder",
        }
    }
}

/// A Meeting that has not started, as the schedule reads it.
struct Scheduled {
    id: Uuid,
    starts_at: OffsetDateTime,
    created_at: OffsetDateTime,
    /// When the current start was set.
    schedule_set_at: OffsetDateTime,
    /// The last change of the start, the place or the link.
    changed_at: Option<OffsetDateTime>,
    cancelled_at: Option<OffsetDateTime>,
}

/// A Guild with book club on.
struct Guild {
    id: Uuid,
    /// Discord's id of the server.
    discord_id: i64,
    /// When book club was last turned on.
    since: OffsetDateTime,
}

/// A post of one Meeting, in every Guild it concerns.
#[derive(Clone, Copy)]
struct Planned {
    kind: Kind,
    at: OffsetDateTime,
    /// When what it tells happened. A Guild whose switch was not on then
    /// skips it.
    since: OffsetDateTime,
}

/// What a post says of its Meeting, as it is when the claim is taken.
struct Claimed {
    starts_at: OffsetDateTime,
    place: Option<String>,
    link: Option<String>,
    /// Whether the place or the link was among what last changed.
    changed_place: bool,
    changed_link: bool,
    description: Option<String>,
}

/// Which Meetings concern a Guild. Today all of them do.
fn concerns(_guild: &Guild, _meeting: &Scheduled) -> bool {
    true
}

/// Every post the Meeting plans, sent or not.
fn plan(meeting: &Scheduled) -> Vec<Planned> {
    let mut planned = vec![Planned {
        kind: Kind::Announced,
        at: meeting.created_at,
        since: meeting.created_at,
    }];
    // Told once left alone, so that quick edits make one post.
    if let Some(changed) = meeting.changed_at {
        planned.push(Planned {
            kind: Kind::Changed,
            at: changed + schedule::QUIET,
            since: changed,
        });
    }
    if let Some(at) = schedule::reminder_at(meeting.starts_at, meeting.schedule_set_at) {
        planned.push(Planned {
            kind: Kind::Reminder,
            at,
            since: at,
        });
    }
    // A cancelled Meeting says nothing but that it is cancelled.
    if let Some(cancelled) = meeting.cancelled_at {
        planned = vec![Planned {
            kind: Kind::Cancelled,
            at: cancelled,
            since: cancelled,
        }];
    }
    // Once the Meeting has started, a post is dropped.
    planned.retain(|p| p.at < meeting.starts_at);
    planned
}

/// Post what is due at `Clock`'s now. The earliest planned time still to come,
/// and never a past one: a post whose claim was released is left to the next
/// wake or hourly tick.
///
/// Without a bot token the database is not read, so nothing is claimed.
pub(crate) async fn run_due(state: &AppState) -> Option<OffsetDateTime> {
    state.discord.http()?;
    let now = state.clock.now();
    let schedule = match read(state, now).await {
        Ok(schedule) => schedule,
        Err(error) => {
            tracing::error!(%error, "cannot read the Meetings to post");
            return None;
        }
    };
    let mut next: Option<OffsetDateTime> = None;
    for meeting in &schedule.meetings {
        for planned in plan(meeting) {
            let guilds = schedule.guilds.iter().filter(|guild| {
                concerns(guild, meeting)
                    // What was planned before the switch was on is skipped.
                    && planned.since >= guild.since
                    && !schedule.claimed.contains(&(
                        meeting.id,
                        planned.kind.as_str().to_owned(),
                        guild.id,
                        planned.at,
                    ))
            });
            for guild in guilds {
                if planned.at > now {
                    next = Some(next.map_or(planned.at, |next| next.min(planned.at)));
                } else if let Err(error) = deliver(state, meeting, guild, planned).await {
                    tracing::error!(
                        %error, meeting_id = %meeting.id, guild_id = %guild.id,
                        kind = planned.kind.as_str(), "Meeting post failed"
                    );
                }
            }
        }
    }
    next
}

struct Schedule {
    guilds: Vec<Guild>,
    meetings: Vec<Scheduled>,
    /// Meeting, kind, Guild and planned time.
    claimed: HashSet<(Uuid, String, Uuid, OffsetDateTime)>,
}

/// The Guilds with book club on, and the Meetings that have not started with
/// their claims.
async fn read(state: &AppState, now: OffsetDateTime) -> Result<Schedule, ApiError> {
    // A Guild left or without a channel is here too: its posts are claimed, so
    // they are not replayed once it can be posted in.
    let guilds = sqlx::query_as!(
        Guild,
        r#"SELECT id, discord_id, book_club_enabled_at AS "since!" FROM guilds
           WHERE book_club_enabled AND book_club_enabled_at IS NOT NULL"#,
    )
    .fetch_all(&state.db)
    .await?;
    let meetings = if guilds.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as!(
            Scheduled,
            "SELECT id, starts_at, created_at, schedule_set_at, changed_at, cancelled_at
             FROM meetings WHERE starts_at > $1 ORDER BY starts_at, id",
            now,
        )
        .fetch_all(&state.db)
        .await?
    };
    let ids: Vec<_> = meetings.iter().map(|m| m.id).collect();
    let claimed = sqlx::query!(
        "SELECT meeting_id, kind, guild_id, planned_at
         FROM meeting_post_claims WHERE meeting_id = ANY($1)",
        &ids,
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|c| (c.meeting_id, c.kind, c.guild_id, c.planned_at))
    .collect();
    Ok(Schedule {
        guilds,
        meetings,
        claimed,
    })
}

/// Claim, then send: only who takes the claim sends, and no transaction is held
/// meanwhile. The claim is given back when the post may be taken later, and
/// kept when the Guild cannot be posted in.
async fn deliver(
    state: &AppState,
    scheduled: &Scheduled,
    guild: &Guild,
    planned: Planned,
) -> Result<(), ApiError> {
    let Some(claimed) = claim(state, scheduled, guild.id, planned).await? else {
        return Ok(());
    };
    let meeting = scheduled.id;
    let kind = planned.kind.as_str();
    let posted = async {
        let books = references::subjects(&state.db, meeting).await?;
        // All a post says of Answers.
        let going = match planned.kind {
            Kind::Reminder => Some(
                answers::users_answering(&state.db, meeting, Some(true))
                    .await?
                    .len(),
            ),
            Kind::Announced | Kind::Changed | Kind::Cancelled => None,
        };
        let text = wording::message(planned.kind, &claimed, &books, going);
        let discord_id: Option<Id<GuildMarker>> = Id::new_checked(guild.discord_id.cast_unsigned());
        let discord_id =
            discord_id.ok_or_else(|| anyhow::anyhow!("a Guild is stored with id 0"))?;
        let nonce = nonce(meeting, guild.id, planned);
        Ok::<_, ApiError>(posts::to_post_channel(state, discord_id, &text, nonce).await)
    }
    .await;
    let guild = guild.id;
    let again = match &posted {
        Ok(Ok(())) => false,
        Ok(Err(error)) => {
            // `NotPosted` never carries what Discord answered.
            tracing::warn!(
                meeting_id = %meeting, guild_id = %guild, kind, %error,
                "Meeting post not sent"
            );
            may_be_taken_later(error)
        }
        // Nothing was sent.
        Err(_) => true,
    };
    if again {
        release(state, meeting, guild, planned).await?;
    }
    posted.map(|_| ())
}

/// Whether a post that failed this way is tried again: Discord could not be
/// reached, answered a server error or refused the token. Any other refusal is
/// of the channel, which is skipped for good.
///
/// `Unanswered` also covers an answer lost once Discord had the message, which
/// then is posted twice: the sender cannot tell the two apart.
fn may_be_taken_later(error: &NotPosted) -> bool {
    match error {
        NotPosted::NoChannel => false,
        NotPosted::Refused(status) => *status == 401 || *status >= 500,
        NotPosted::NoBot | NotPosted::Settings(_) | NotPosted::Unanswered => true,
    }
}

/// Take the claim; None when this process did not. The Meeting and the switch
/// are checked again, as either may have changed since they were read: a
/// "changed" post is for the change it was planned from, and a Reminder for the
/// start.
async fn claim(
    state: &AppState,
    meeting: &Scheduled,
    guild: Uuid,
    planned: Planned,
) -> Result<Option<Claimed>, ApiError> {
    let claimed = sqlx::query_as!(
        Claimed,
        "WITH taken AS (
             INSERT INTO meeting_post_claims (meeting_id, kind, guild_id, planned_at, claimed_at)
             SELECT m.id, $2, g.id, $4, $5 FROM meetings m, guilds g
             WHERE m.id = $1 AND g.id = $3 AND m.starts_at > $5
               AND (m.cancelled_at IS NULL OR $2 = 'cancelled')
               AND ($2 <> 'changed' OR m.changed_at = $6)
               AND ($2 <> 'reminder' OR m.schedule_set_at = $7)
               AND g.book_club_enabled AND g.book_club_enabled_at <= $8
             ON CONFLICT DO NOTHING
             RETURNING meeting_id
         )
         SELECT m.starts_at, m.place, m.link, m.changed_place, m.changed_link, m.description
         FROM meetings m JOIN taken t ON t.meeting_id = m.id",
        meeting.id,
        planned.kind.as_str(),
        guild,
        planned.at,
        state.clock.now(),
        meeting.changed_at,
        meeting.schedule_set_at,
        planned.since,
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(claimed)
}

async fn release(
    state: &AppState,
    meeting: Uuid,
    guild: Uuid,
    planned: Planned,
) -> Result<(), ApiError> {
    sqlx::query!(
        "DELETE FROM meeting_post_claims
         WHERE meeting_id = $1 AND kind = $2 AND guild_id = $3 AND planned_at = $4",
        meeting,
        planned.kind.as_str(),
        guild,
        planned.at,
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

/// The claim key as Discord's nonce.
fn nonce(meeting: Uuid, guild: Uuid, planned: Planned) -> u64 {
    let mut hash = Sha256::new();
    hash.update(meeting.as_bytes());
    hash.update(planned.kind.as_str());
    hash.update(guild.as_bytes());
    hash.update(planned.at.unix_timestamp_nanos().to_be_bytes());
    let mut first = [0; 8];
    first.copy_from_slice(&hash.finalize()[..8]);
    u64::from_be_bytes(first)
}
