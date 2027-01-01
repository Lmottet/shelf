//! The Guild settings the bot acts on, held in memory (`reload`). Read again
//! after a change, before a Meeting post and once they are old. After a change
//! the old ones serve no more: a `/shh` or a switch turned off must hold.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use time::OffsetDateTime;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker},
};

use super::{guilds::DiscordId, reload::Reloading};
use crate::state::AppState;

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

#[derive(Debug, Default)]
pub(super) struct Cache(Reloading<Loaded>);

impl Cache {
    /// What is held no longer matches the database. For the timer's own
    /// writes: it must not wake itself. Anything else calls [`saved`].
    pub(super) async fn forget(&self) {
        self.0.forget().await;
    }
}

/// A write to `guilds` from outside the timer is committed: what is held
/// serves no more, and the timer works out again what is due.
pub(crate) async fn saved(state: &AppState) {
    state.discord.settings.forget().await;
    state.timer_wake.notify_one();
}

/// Have the next read come from the database. For what must not miss a
/// change another process served, as during a deploy.
pub(crate) async fn reload_settings(state: &AppState) {
    state.discord.settings.forget().await;
}

/// What is held, read again first when it is due.
async fn read(state: &AppState) -> Result<Arc<Loaded>, sqlx::Error> {
    let compare = |held: &Loaded, fresh: &Loaded| {
        // Another process, or a script, changed when a Song is due.
        if held.song_times() != fresh.song_times() {
            state.timer_wake.notify_one();
        }
    };
    let cache = &state.discord.settings.0;
    cache.get(&state.clock, || load(state), compare).await
}

/// Where timed posts go in a Guild; `None` when no channel is chosen or the bot
/// is not in the Guild.
pub(super) async fn post_channel(
    state: &AppState,
    guild: Id<GuildMarker>,
) -> Result<Option<Id<ChannelMarker>>, sqlx::Error> {
    let loaded = read(state).await?;
    Ok(loaded.guilds.get(&guild.get()).and_then(|settings| {
        settings
            .post_channel_id
            .filter(|_| !loaded.left.contains(&guild.get()))
    }))
}

/// The Guilds the bot is in with random Songs on, and when each is due.
pub(super) async fn song_times(
    state: &AppState,
) -> Result<Vec<(Id<GuildMarker>, Option<OffsetDateTime>)>, sqlx::Error> {
    let loaded = read(state).await?;
    Ok((loaded.song_times().into_iter())
        .filter_map(|(guild, at)| Some((Id::new_checked(guild)?, at)))
        .collect())
}

/// The settings of a Guild; `None` when the bot has never been in it.
pub async fn guild_settings(
    state: &AppState,
    guild: Id<GuildMarker>,
) -> Result<Option<GuildSettings>, sqlx::Error> {
    Ok(read(state).await?.guilds.get(&guild.get()).cloned())
}

async fn load(state: &AppState) -> Result<Loaded, sqlx::Error> {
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
