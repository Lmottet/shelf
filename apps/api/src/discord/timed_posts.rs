//! What the bot posts on its own: a job of the server timer. A Birthday is due
//! at 08:00 Paris time on its day, in each of its Guilds with Birthdays on, and
//! until midnight. Whether something is due is worked out from what is held in
//! memory; the database is written only to claim a post, so that it goes out
//! once, whoever else runs this.

use sha2::{Digest, Sha256};
use time::{Date, Month, OffsetDateTime};
use twilight_model::id::{Id, marker::GuildMarker};
use uuid::Uuid;

use super::{
    content::{self, birthdays},
    posts, settings,
};
use crate::{
    clock::{in_paris, paris_at},
    state::AppState,
};

const BIRTHDAY_HOUR: u8 = 8;

/// Post what is due now. The next instant something is due, always after now.
pub(crate) async fn run_due(state: &AppState) -> Option<OffsetDateTime> {
    // Without a bot nothing is ever due, and nothing is claimed.
    state.discord.http()?;
    let content = match content::content(state).await {
        Ok(content) => content,
        Err(error) => {
            tracing::warn!(%error, "Discord content not read, nothing posted");
            return None;
        }
    };
    let now = state.clock.now();
    let paris = in_paris(now);
    let today = paris.date();
    if paris.hour() >= BIRTHDAY_HOUR {
        for birthday in &content.birthdays {
            if day_in(birthday, today.year()) != Some(today) {
                continue;
            }
            for &guild in &birthday.guilds {
                if let Err(error) = post_birthday(state, birthday, guild, today).await {
                    let birthday = birthday.id;
                    tracing::warn!(%guild, %birthday, %error, "Birthday not posted");
                }
            }
        }
    }
    next_birthday(&content.birthdays, now)
}

/// The day a Birthday is posted on in `year`: 29 February is the 28th in a year
/// without it.
fn day_in(birthday: &birthdays::Cached, year: i32) -> Option<Date> {
    let month = Month::try_from(u8::try_from(birthday.month).ok()?).ok()?;
    let day = u8::try_from(birthday.day).ok()?;
    Date::from_calendar_date(year, month, day.min(month.length(year))).ok()
}

/// When the next Birthday is due after `now`.
fn next_birthday(birthdays: &[birthdays::Cached], now: OffsetDateTime) -> Option<OffsetDateTime> {
    let year = in_paris(now).year();
    birthdays
        .iter()
        .filter(|birthday| !birthday.guilds.is_empty())
        .filter_map(|birthday| {
            [year, year + 1]
                .into_iter()
                .filter_map(|year| paris_at(day_in(birthday, year)?, BIRTHDAY_HOUR.cast_signed()))
                .find(|&at| at > now)
        })
        .min()
}

/// Claim one Birthday of `date` in one Guild, and post it if this call is the
/// one that claimed it. Nothing is claimed while the Guild has no channel, so
/// that choosing one the same day still posts.
async fn post_birthday(
    state: &AppState,
    birthday: &birthdays::Cached,
    guild: Id<GuildMarker>,
    date: Date,
) -> Result<(), posts::NotPosted> {
    let settings = settings::guild_settings(state, guild).await?;
    if !settings.is_some_and(|settings| settings.birthdays_enabled) {
        return Ok(());
    }
    if settings::post_channel(state, guild).await?.is_none() {
        return Err(posts::NotPosted::NoChannel);
    }
    // The database has the last word on what memory may hold too long.
    let claimed = sqlx::query_scalar!(
        "INSERT INTO timed_posts (guild_id, kind, date, birthday_id, claimed_at)
         SELECT g.id, 'birthday', $3, l.birthday_id, $4
         FROM birthday_guilds l JOIN guilds g ON g.id = l.guild_id
         WHERE l.birthday_id = $1 AND g.discord_id = $2
           AND g.birthdays_enabled AND g.left_at IS NULL
         ON CONFLICT DO NOTHING
         RETURNING guild_id",
        birthday.id,
        guild.get().cast_signed(),
        date,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(claimed) = claimed else {
        return Ok(());
    };
    let nonce = nonce(claimed, "birthday", date, birthday.id);
    posts::to_post_channel(state, guild, &birthday.body, nonce).await
}

/// The claim's key as Discord's nonce.
fn nonce(guild: Uuid, kind: &str, date: Date, entry: Uuid) -> u64 {
    let mut hash = Sha256::new();
    hash.update(guild.as_bytes());
    hash.update(kind);
    hash.update(date.to_julian_day().to_be_bytes());
    hash.update(entry.as_bytes());
    let mut first = [0; 8];
    first.copy_from_slice(&hash.finalize()[..8]);
    u64::from_be_bytes(first)
}
