//! Meeting posts: which are due, in which Guilds, and their claims. Everything
//! is computed when the timer runs; only the claims are stored.
//!
//! A new kind is a variant of [`Kind`] (the table already holds all four), a
//! line in [`plan`] and its words in [`wording`].

mod wording;

use std::collections::HashSet;

use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

use super::references;
use crate::{
    discord::post::{self, Posted},
    error::ApiError,
    state::AppState,
};

/// Which post of a Meeting a claim is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Announced,
}

impl Kind {
    /// As `meeting_post_claims.kind` holds it.
    fn as_str(self) -> &'static str {
        match self {
            Kind::Announced => "announced",
        }
    }
}

/// A Meeting that has not started, as the schedule reads it.
struct Scheduled {
    id: Uuid,
    starts_at: OffsetDateTime,
    created_at: OffsetDateTime,
    cancelled_at: Option<OffsetDateTime>,
}

/// A Guild with book club on.
struct Guild {
    id: Uuid,
    /// When book club was last turned on.
    since: OffsetDateTime,
}

/// A post of one Meeting, in every Guild it concerns.
#[derive(Clone, Copy)]
struct Planned {
    kind: Kind,
    at: OffsetDateTime,
}

/// What a post says of its Meeting, as it is when the claim is taken.
struct Claimed {
    starts_at: OffsetDateTime,
    place: Option<String>,
    link: Option<String>,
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
    }];
    // A cancelled Meeting is no longer announced.
    if meeting.cancelled_at.is_some() {
        planned.retain(|p| p.kind != Kind::Announced);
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
                    && planned.at >= guild.since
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
                } else if let Err(error) = deliver(state, meeting.id, guild.id, planned).await {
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
        r#"SELECT id, book_club_enabled_at AS "since!" FROM guilds
           WHERE book_club_enabled AND book_club_enabled_at IS NOT NULL"#,
    )
    .fetch_all(&state.db)
    .await?;
    let meetings = if guilds.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as!(
            Scheduled,
            "SELECT id, starts_at, created_at, cancelled_at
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
/// meanwhile. The claim is given back when Discord certainly did not take the
/// post, and kept otherwise.
async fn deliver(
    state: &AppState,
    meeting: Uuid,
    guild: Uuid,
    planned: Planned,
) -> Result<(), ApiError> {
    let Some(claimed) = claim(state, meeting, guild, planned).await? else {
        return Ok(());
    };
    let kind = planned.kind.as_str();
    let posted: Result<Posted, ApiError> = async {
        let books = references::subjects(&state.db, meeting).await?;
        let text = wording::message(planned.kind, &claimed, &books);
        let nonce = nonce(meeting, guild, planned);
        Ok(post::post_in_guild(state, guild, &text, &nonce).await?)
    }
    .await;
    match &posted {
        Ok(Posted::Sent) => {}
        Ok(Posted::Nowhere) => tracing::warn!(
            meeting_id = %meeting, guild_id = %guild, kind,
            "Meeting post skipped: the Guild is left or has no channel"
        ),
        Ok(Posted::Refused(status)) => tracing::warn!(
            meeting_id = %meeting, guild_id = %guild, kind, status,
            "Meeting post skipped: Discord refused it"
        ),
        Ok(Posted::Unknown) => tracing::warn!(
            meeting_id = %meeting, guild_id = %guild, kind,
            "no answer from Discord: the Meeting post is not tried again"
        ),
        Ok(Posted::NotTaken) => tracing::warn!(
            meeting_id = %meeting, guild_id = %guild, kind,
            "Discord did not take the Meeting post: it will be tried again"
        ),
        Err(_) => {}
    }
    if matches!(posted, Ok(Posted::NotTaken) | Err(_)) {
        release(state, meeting, guild, planned).await?;
    }
    posted.map(|_| ())
}

/// Take the claim; None when this process did not. The Meeting and the switch
/// are checked again, as either may have changed since they were read.
async fn claim(
    state: &AppState,
    meeting: Uuid,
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
               AND g.book_club_enabled AND g.book_club_enabled_at <= $4
             ON CONFLICT DO NOTHING
             RETURNING meeting_id
         )
         SELECT m.starts_at, m.place, m.link, m.description
         FROM meetings m JOIN taken t ON t.meeting_id = m.id",
        meeting,
        planned.kind.as_str(),
        guild,
        planned.at,
        state.clock.now(),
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

/// The claim key as Discord's nonce, which takes 25 characters.
fn nonce(meeting: Uuid, guild: Uuid, planned: Planned) -> String {
    let key = format!(
        "{meeting}/{}/{guild}/{}",
        planned.kind.as_str(),
        planned.at.unix_timestamp_nanos()
    );
    let digest = Sha256::digest(key.as_bytes());
    digest.iter().take(12).map(|b| format!("{b:02x}")).collect()
}
