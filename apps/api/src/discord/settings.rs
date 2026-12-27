//! The Guild settings the bot acts on, held in memory so that a message or a
//! command does not cost a query. Read again after a change, when a timed post is
//! due and once they are 5 minutes old; nothing reloads them while nothing asks.

use std::collections::{HashMap, HashSet};

use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker},
};

use super::guilds::DiscordId;
use crate::state::AppState;

const RELOAD_AFTER: Duration = Duration::minutes(5);

/// What an Admin chose for one Guild.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one independent switch per column"
)]
pub struct GuildSettings {
    pub commands_enabled: bool,
    pub reactions_enabled: bool,
    pub birthdays_enabled: bool,
    pub songs_enabled: bool,
    pub book_club_enabled: bool,
    pub post_channel_id: Option<Id<ChannelMarker>>,
    /// Until when `/shh` silences Reactions and random Songs; it may be past.
    pub silenced_until: Option<OffsetDateTime>,
    /// When the next random Song is due; `None` until one is picked.
    pub next_song_at: Option<OffsetDateTime>,
}

impl GuildSettings {
    pub(super) fn any_fun_enabled(&self) -> bool {
        self.commands_enabled
            || self.reactions_enabled
            || self.birthdays_enabled
            || self.songs_enabled
    }

    pub(super) fn is_silenced(&self, now: OffsetDateTime) -> bool {
        self.silenced_until.is_some_and(|until| now < until)
    }
}

#[derive(Debug)]
struct Loaded {
    at: OffsetDateTime,
    guilds: HashMap<u64, GuildSettings>,
    /// The Guilds the bot has left.
    left: HashSet<u64>,
}

impl Loaded {
    /// The Guilds the bot is in with random Songs on, and when each is due.
    fn song_times(&self) -> HashMap<u64, Option<OffsetDateTime>> {
        self.guilds
            .iter()
            .filter(|(id, settings)| settings.songs_enabled && !self.left.contains(id))
            .map(|(&id, settings)| (id, settings.next_song_at))
            .collect()
    }
}

/// Locked while loading, so that a load started before a change cannot store
/// what it read after the change was announced.
#[derive(Debug, Default)]
pub(super) struct Cache(Mutex<Option<Loaded>>);

impl Cache {
    /// What is held no longer matches the database.
    pub(super) async fn changed(&self) {
        *self.0.lock().await = None;
    }
}

/// Have the next read come from the database. For what must not miss a
/// change another process served, as during a deploy.
pub(crate) async fn reload_settings(state: &AppState) {
    state.discord.settings.changed().await;
}

/// What is held, read again first when it is due.
async fn read<T>(state: &AppState, from: impl FnOnce(&Loaded) -> T) -> Result<T, sqlx::Error> {
    let mut cache = state.discord.settings.0.lock().await;
    let now = state.clock.now();
    let loaded = match &mut *cache {
        Some(loaded) if now - loaded.at < RELOAD_AFTER => loaded,
        slot => {
            let fresh = load(state, now).await?;
            // Another process, or a script, changed when a Song is due.
            if (slot.as_ref()).is_some_and(|held| held.song_times() != fresh.song_times()) {
                state.timer_wake.notify_one();
            }
            slot.insert(fresh)
        }
    };
    Ok(from(loaded))
}

/// Where timed posts go in a Guild; `None` when no channel is chosen or the bot
/// is not in the Guild.
pub(super) async fn post_channel(
    state: &AppState,
    guild: Id<GuildMarker>,
) -> Result<Option<Id<ChannelMarker>>, sqlx::Error> {
    read(state, |loaded| {
        let settings = loaded.guilds.get(&guild.get())?;
        settings
            .post_channel_id
            .filter(|_| !loaded.left.contains(&guild.get()))
    })
    .await
}

/// The Guilds the bot is in with random Songs on, and when each is due.
pub(super) async fn song_times(
    state: &AppState,
) -> Result<Vec<(Id<GuildMarker>, Option<OffsetDateTime>)>, sqlx::Error> {
    read(state, |loaded| {
        (loaded.song_times().into_iter())
            .filter_map(|(guild, at)| Some((Id::new_checked(guild)?, at)))
            .collect()
    })
    .await
}

/// The settings of a Guild; `None` when the bot has never been in it.
pub async fn guild_settings(
    state: &AppState,
    guild: Id<GuildMarker>,
) -> Result<Option<GuildSettings>, sqlx::Error> {
    read(state, |loaded| loaded.guilds.get(&guild.get()).cloned()).await
}

async fn load(state: &AppState, now: OffsetDateTime) -> Result<Loaded, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT discord_id AS "discord_id: DiscordId", commands_enabled, reactions_enabled,
                  birthdays_enabled, songs_enabled, book_club_enabled, silenced_until,
                  next_song_at,
                  post_channel_id AS "post_channel_id: DiscordId", left_at IS NOT NULL AS "left!"
           FROM guilds"#
    )
    .fetch_all(&state.db)
    .await?;
    let mut loaded = Loaded {
        at: now,
        guilds: HashMap::new(),
        left: HashSet::new(),
    };
    for row in rows {
        let Some(guild) = row.discord_id.id::<GuildMarker>() else {
            continue;
        };
        if row.left {
            loaded.left.insert(guild.get());
        }
        let settings = GuildSettings {
            commands_enabled: row.commands_enabled,
            reactions_enabled: row.reactions_enabled,
            birthdays_enabled: row.birthdays_enabled,
            songs_enabled: row.songs_enabled,
            book_club_enabled: row.book_club_enabled,
            post_channel_id: row.post_channel_id.and_then(DiscordId::id),
            silenced_until: row.silenced_until,
            next_song_at: row.next_song_at,
        };
        loaded.guilds.insert(guild.get(), settings);
    }
    Ok(loaded)
}
