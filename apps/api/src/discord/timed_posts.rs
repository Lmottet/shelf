//! What the bot posts on its own: a job of the server timer. A Birthday is due
//! at 08:00 Paris time on its day, in each of its Guilds with Birthdays on, and
//! until midnight. A random Song is due every 8 to 12 days in each Guild with
//! them on, between 12:00 and 20:00, and until 2 hours later. Whether something
//! is due is worked out from what is held in memory; the database is written
//! only to claim a post, so that it goes out once, whoever else runs this.

use time::{Date, Duration, Month, OffsetDateTime};
use twilight_model::id::{Id, marker::GuildMarker};

use super::{
    content::{self, birthdays, songs},
    posts, settings,
};
use crate::{
    clock::{in_paris, paris_at},
    state::AppState,
};

const BIRTHDAY_HOUR: u8 = 8;
/// A random Song falls in this many hours from this one, in Paris.
const SONG_HOUR: i8 = 12;
const SONG_HOURS: u64 = 8;
/// The fewest days between two random Songs, and how many more there may be.
const SONG_DAYS: u64 = 8;
const SONG_DAYS_SPREAD: u64 = 5;
/// A Song missed by more is skipped.
const SONG_LATEST: Duration = Duration::hours(2);

/// Post what is due now. The next instant something is due, always after now.
pub(crate) async fn run_due(state: &AppState) -> Option<OffsetDateTime> {
    // Without a bot nothing is ever due, and nothing is claimed.
    state.discord.http()?;
    [birthdays_due(state).await, songs_due(state).await]
        .into_iter()
        .flatten()
        .min()
}

async fn birthdays_due(state: &AppState) -> Option<OffsetDateTime> {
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
    // It gives the text as it is now; a Birthday moved meanwhile is not claimed.
    let claimed = sqlx::query!(
        r#"WITH claim AS (
             INSERT INTO timed_posts (guild_id, kind, date, birthday_id, claimed_at)
             SELECT g.id, 'birthday', $3, b.id, $4
             FROM birthdays b
             JOIN birthday_guilds l ON l.birthday_id = b.id
             JOIN guilds g ON g.id = l.guild_id
             WHERE b.id = $1 AND g.discord_id = $2 AND b.month = $5 AND b.day = $6
               AND g.birthdays_enabled AND g.left_at IS NULL
             ON CONFLICT DO NOTHING
             RETURNING guild_id, birthday_id
           )
           SELECT c.guild_id AS "guild_id!", b.body
           FROM claim c JOIN birthdays b ON b.id = c.birthday_id"#,
        birthday.id,
        guild.get().cast_signed(),
        date,
        state.clock.now(),
        birthday.month,
        birthday.day,
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(claimed) = claimed else {
        return Ok(());
    };
    let nonce = posts::nonce(&[
        claimed.guild_id.as_bytes(),
        b"birthday",
        &date.to_julian_day().to_be_bytes(),
        birthday.id.as_bytes(),
    ]);
    posts::to_post_channel(state, guild, &claimed.body, nonce).await
}

/// When a random Song picked at `now` is due: 8 to 12 days later in Paris, at
/// any second between 12:00 and 20:00.
pub(super) fn song_time(now: OffsetDateTime) -> OffsetDateTime {
    // Without randomness from the system, the earliest.
    let random = getrandom::u64().unwrap_or_default();
    let days = SONG_DAYS + random % SONG_DAYS_SPREAD;
    let seconds = random / SONG_DAYS_SPREAD % (SONG_HOURS * 3600);
    let later = Duration::days(days.cast_signed());
    // `None` only past the ends of the calendar.
    in_paris(now)
        .date()
        .checked_add(later)
        .and_then(|date| paris_at(date, SONG_HOUR))
        .map_or(now + later, |noon| {
            noon + Duration::seconds(seconds.cast_signed())
        })
}

/// Post the random Songs due now, and pick the times that are missing. The next
/// instant one is due, always after now.
async fn songs_due(state: &AppState) -> Option<OffsetDateTime> {
    let guilds = read_song_times(state).await?;
    let now = state.clock.now();
    let mut swapped = false;
    for (guild, due) in guilds {
        if due.is_some_and(|due| due > now) {
            continue;
        }
        swapped = true;
        if let Err(error) = song(state, guild, due).await {
            tracing::warn!(%guild, %error, "Song not posted");
        }
    }
    if swapped {
        // Won or lost, what is held no longer says when the next one is.
        state.discord.settings.changed().await;
    }
    let guilds = read_song_times(state).await?;
    (guilds.into_iter())
        .filter_map(|(_, due)| due)
        .filter(|&due| due > now)
        .min()
}

async fn read_song_times(
    state: &AppState,
) -> Option<Vec<(Id<GuildMarker>, Option<OffsetDateTime>)>> {
    settings::song_times(state)
        .await
        .inspect_err(|error| tracing::warn!(%error, "Discord settings not read, no Song posted"))
        .ok()
}

/// Swap the Guild's `due` time for the next one, and post a Song if this call is
/// the one that did and the Song is neither late nor silenced. With no time yet,
/// one is only picked.
async fn song(
    state: &AppState,
    guild: Id<GuildMarker>,
    due: Option<OffsetDateTime>,
) -> Result<(), posts::NotPosted> {
    // Read first: a failure here must not use the time up.
    let content = content::content(state).await?;
    let now = state.clock.now();
    let claimed = sqlx::query!(
        "UPDATE guilds SET next_song_at = $3
         WHERE discord_id = $1 AND next_song_at IS NOT DISTINCT FROM $2
           AND songs_enabled AND left_at IS NULL
         RETURNING id, silenced_until",
        guild.get().cast_signed(),
        due,
        song_time(now),
    )
    .fetch_optional(&state.db)
    .await?;
    let (Some(claimed), Some(due)) = (claimed, due) else {
        return Ok(());
    };
    // The database has the last word on a silence.
    let silenced = claimed.silenced_until.is_some_and(|until| due < until);
    if silenced || now - due > SONG_LATEST {
        tracing::info!(%guild, silenced, "Song skipped");
        return Ok(());
    }
    let shown: Vec<&songs::Cached> = (content.songs.iter())
        .filter(|song| song.shown.in_guild(guild.get()))
        .collect();
    let Some(song) = content::any_of(&shown) else {
        return Ok(());
    };
    // The claimed instant: a second Song the same day is another message.
    let instant = due.unix_timestamp_nanos().to_be_bytes();
    let nonce = posts::nonce(&[
        claimed.id.as_bytes(),
        b"song",
        &instant,
        claimed.id.as_bytes(),
    ]);
    posts::to_post_channel(state, guild, &song.body, nonce).await
}
