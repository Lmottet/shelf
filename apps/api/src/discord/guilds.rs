//! Guilds: the Discord servers the bot is in, or has been in. The bot writes
//! them from gateway events; Admins list them.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize, Serializer};
use time::OffsetDateTime;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{commands, content, reload::see_through, settings, timed_posts};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Patch, Path},
    ids::GuildId,
    state::AppState,
};

/// A Discord id as Postgres holds it, having no unsigned type. They are
/// timestamps, far below `i64::MAX`. On the wire it is a string of digits.
#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(transparent)]
pub(super) struct DiscordId(i64);

impl DiscordId {
    /// `None` for 0, which is no id.
    pub(super) fn id<T>(self) -> Option<Id<T>> {
        Id::new_checked(self.0.cast_unsigned())
    }
}

impl<T> From<Id<T>> for DiscordId {
    fn from(id: Id<T>) -> Self {
        Self(id.get().cast_signed())
    }
}

impl Serialize for DiscordId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

/// The only column list of a `Guild`: `head` ends where the columns start.
macro_rules! guild_query {
    ($head:tt, $tail:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            Guild,
            $head
                + r#" id, discord_id AS "discord_id: DiscordId", name, commands_enabled,
                      reactions_enabled, birthdays_enabled, songs_enabled,
                      book_club_id, post_channel_id::text AS post_channel_id, left_at,
                      silenced_until, next_song_at "#
                + $tail,
            $($arg),*
        )
    };
}

/// A Discord server the bot is in, or has been in, with its settings.
#[derive(Serialize, ToSchema)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one independent switch per column and per field on the wire"
)]
pub(crate) struct Guild {
    id: Uuid,
    /// Discord's id of the server: digits, too large for a JSON number.
    #[schema(value_type = String)]
    discord_id: DiscordId,
    name: String,
    /// Whether fun slash commands are on.
    commands_enabled: bool,
    reactions_enabled: bool,
    birthdays_enabled: bool,
    songs_enabled: bool,
    /// Whether Meeting posts are on.
    /// The one Book club whose Meetings are posted here; null for none.
    book_club_id: Option<Uuid>,
    /// Discord's id of the channel for timed posts, if one is chosen.
    post_channel_id: Option<String>,
    /// When the bot was removed; null while it is in the Guild.
    #[serde(with = "time::serde::rfc3339::option")]
    left_at: Option<OffsetDateTime>,
    /// Until when `/shh` silences the bot's Reactions and random Songs; null when
    /// it does not.
    #[serde(with = "time::serde::rfc3339::option")]
    silenced_until: Option<OffsetDateTime>,
    /// When the next random Song is due; null when they are off, and until a
    /// time is picked.
    #[serde(with = "time::serde::rfc3339::option")]
    next_song_at: Option<OffsetDateTime>,
}

impl Guild {
    /// As it is at `now`: a silence that has ended is none.
    fn at(mut self, now: OffsetDateTime) -> Self {
        self.silenced_until = self.silenced_until.filter(|&until| now < until);
        self.next_song_at = self.next_song_at.filter(|_| self.songs_enabled);
        self
    }
}

/// List every Guild, those the bot has left at the bottom.
///
/// Admin only. Within each part, by name.
#[utoipa::path(
    get,
    operation_id = "list_guilds",
    path = "/discord/guilds",
    tag = "discord",
    responses(
        (status = 200, description = "All Guilds, left ones last", body = Vec<Guild>),
    )
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Guild>>, ApiError> {
    let guilds = guild_query!(
        "SELECT",
        "FROM guilds ORDER BY left_at IS NOT NULL, lower(name), id",
    )
    .fetch_all(&state.db)
    .await?;
    let now = state.clock.now();
    Ok(Json(
        guilds.into_iter().map(|guild| guild.at(now)).collect(),
    ))
}

/// A change to a Guild's settings. Absent fields stay.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateGuild {
    /// Whether fun slash commands are on. Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    commands_enabled: Patch<bool>,
    /// Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    reactions_enabled: Patch<bool>,
    /// Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    birthdays_enabled: Patch<bool>,
    /// Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    songs_enabled: Patch<bool>,
    /// `null` posts no Meetings.
    #[serde(default)]
    #[schema(value_type = Option<Uuid>)]
    book_club_id: Patch<Uuid>,
    /// Discord's id of the channel for timed posts, or null for none.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    post_channel_id: Patch<String>,
}

/// A channel id as it is stored: digits, positive.
fn channel_id(wire: &str) -> Result<i64, ApiError> {
    wire.parse()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| ApiError::Validation("post_channel_id is not a channel id".into()))
}

/// Change a Guild's feature switches or its channel for timed posts.
///
/// Admin only. The channel is not checked against Discord, so saving works
/// while Discord cannot be reached.
#[utoipa::path(
    patch,
    operation_id = "update_guild",
    path = "/discord/guilds/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Guild id")),
    request_body = UpdateGuild,
    responses(
        (status = 200, description = "The Guild with its new settings", body = Guild),
        (status = 404, description = "No Guild with this id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A switch set to null, or not a channel id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<GuildId>,
    Json(input): Json<UpdateGuild>,
) -> Result<Json<Guild>, ApiError> {
    let commands = input.commands_enabled.required("commands_enabled")?;
    let reactions = input.reactions_enabled.required("reactions_enabled")?;
    let birthdays = input.birthdays_enabled.required("birthdays_enabled")?;
    let songs = input.songs_enabled.required("songs_enabled")?;
    let sets_club = input.book_club_id.is_given();
    let club = input.book_club_id.as_value().copied();
    let sets_channel = input.post_channel_id.is_given();
    let channel = input
        .post_channel_id
        .as_value()
        .map(|wire| channel_id(wire))
        .transpose()?;
    // One statement touching only what was named, so two quick edits of
    // different settings cannot undo each other.
    let guild = guild_query!(
        r#"UPDATE guilds
           SET commands_enabled = COALESCE($2, commands_enabled),
               reactions_enabled = COALESCE($3, reactions_enabled),
               birthdays_enabled = COALESCE($4, birthdays_enabled),
               songs_enabled = COALESCE($5, songs_enabled),
               post_channel_id = CASE WHEN $6 THEN $7 ELSE post_channel_id END,
               updated_at = $8,
               book_club_id = CASE WHEN $9 THEN $11 ELSE book_club_id END,
               -- Kept in step until the column goes.
               book_club_enabled = CASE WHEN $9 THEN $11::uuid IS NOT NULL
                                        ELSE book_club_enabled END,
               -- Reads the old club: choosing it again keeps the instant, and
               -- another one posts nothing planned before now.
               book_club_enabled_at = CASE WHEN $9 AND $11::uuid IS NOT NULL
                                                AND book_club_id IS DISTINCT FROM $11 THEN $8
                                           ELSE book_club_enabled_at END,
               -- Turning Songs on picks a time, saying so again keeps it.
               next_song_at = CASE WHEN $5 AND NOT songs_enabled THEN $10
                                   WHEN NOT $5 THEN NULL
                                   ELSE next_song_at END
           WHERE id = $1
           RETURNING"#,
        "",
        id.get(),
        commands,
        reactions,
        birthdays,
        songs,
        sets_channel,
        channel,
        state.clock.now(),
        sets_club,
        timed_posts::song_time(state.clock.now()),
        club,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(crate::error::on_constraint(
        "guilds_book_club_id_fkey",
        ApiError::Validation("book_club_id is not a Book club".into()),
    ))?
    .ok_or(ApiError::NotFound)?;
    let switched = [commands, reactions, birthdays, songs]
        .iter()
        .any(Option::is_some);
    let register = (switched && guild.left_at.is_none()).then_some(guild.discord_id);
    apply(&state, register).await;
    Ok(Json(guild.at(state.clock.now())))
}

/// Pick another time for a Guild's next random Song.
///
/// Admin only. 8 to 12 days from now, between 12:00 and 20:00 in Paris. A Guild
/// with random Songs off is left without one.
#[utoipa::path(
    post,
    operation_id = "reset_next_song",
    path = "/discord/guilds/{id}/next-song",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Guild id")),
    responses(
        (status = 200, description = "The Guild with its new time", body = Guild),
        (status = 404, description = "No Guild with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn reset_next_song(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<GuildId>,
) -> Result<Json<Guild>, ApiError> {
    let now = state.clock.now();
    let guild = guild_query!(
        "UPDATE guilds
         SET next_song_at = CASE WHEN songs_enabled THEN $2::timestamptz END, updated_at = $3
         WHERE id = $1
         RETURNING",
        "",
        id.get(),
        timed_posts::song_time(now),
        now,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    apply(&state, None).await;
    Ok(Json(guild.at(state.clock.now())))
}

/// Bring the bot in line with a change that is saved already, the slash
/// commands of `register` with its switches, and the timer. In a task of its own, so that a
/// request that is dropped cannot leave the bot on the old settings. A Discord
/// that refuses is only logged, and a slow one is left to finish on its own.
pub(super) async fn apply(state: &AppState, register: Option<DiscordId>) {
    let wait = state.config.provider_timeout;
    let state = state.clone();
    let applying = async move {
        settings::saved(&state).await;
        if let Some(guild) = register.and_then(DiscordId::id) {
            commands::register_guild(state, guild).await;
        }
    };
    see_through(wait, "apply Guild settings", applying).await;
}

/// Delete a Guild the bot has left, with its settings, for good.
///
/// Admin only. A Guild the bot is still in is refused.
#[utoipa::path(
    delete,
    operation_id = "delete_guild",
    path = "/discord/guilds/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Guild id")),
    responses(
        (status = 204, description = "The Guild is deleted"),
        (status = 404, description = "No Guild with this id", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The bot is still in the Guild (`guild_joined`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<GuildId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM guilds WHERE id = $1 AND left_at IS NOT NULL",
        id.get()
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        let joined = sqlx::query_scalar!("SELECT 1 FROM guilds WHERE id = $1", id.get())
            .fetch_optional(&state.db)
            .await?;
        return Err(match joined {
            Some(_) => ApiError::GUILD_JOINED,
            None => ApiError::NotFound,
        });
    }
    // A Guild that comes back must not find the content it was listed in.
    // Together, so that a request dropped during one does not skip the other.
    tokio::join!(content::changed(&state), apply(&state, None));
    Ok(StatusCode::NO_CONTENT)
}

/// Record a Guild the bot is in. A repeated join changes only the name; a join
/// after a removal brings the Guild back with the settings it had.
pub(super) async fn joined(
    state: &AppState,
    discord_id: Id<GuildMarker>,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO guilds (id, discord_id, name, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $4)
         ON CONFLICT (discord_id) DO UPDATE
         SET name = excluded.name, left_at = NULL, updated_at = excluded.updated_at
         WHERE guilds.name <> excluded.name OR guilds.left_at IS NOT NULL",
        GuildId::new().get(),
        DiscordId::from(discord_id) as DiscordId,
        name,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    // A new Guild has settings at once, and one that comes back may have a
    // timed post due. A rename changes no setting.
    settings::saved(state).await;
    Ok(())
}

pub(super) async fn renamed(
    state: &AppState,
    discord_id: Id<GuildMarker>,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE guilds SET name = $2, updated_at = $3 WHERE discord_id = $1 AND name <> $2",
        DiscordId::from(discord_id) as DiscordId,
        name,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

/// The bot was removed from a Guild; its settings stay.
pub(super) async fn left(state: &AppState, discord_id: Id<GuildMarker>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE guilds SET left_at = $2, updated_at = $2
         WHERE discord_id = $1 AND left_at IS NULL",
        DiscordId::from(discord_id) as DiscordId,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    settings::saved(state).await;
    Ok(())
}

/// The bot is in the `present` Guilds and no other.
pub(super) async fn left_all_but(
    state: &AppState,
    present: &[Id<GuildMarker>],
) -> Result<(), sqlx::Error> {
    let present: Vec<i64> = present.iter().map(|&id| DiscordId::from(id).0).collect();
    sqlx::query!(
        "UPDATE guilds SET left_at = $2, updated_at = $2
         WHERE left_at IS NULL AND discord_id <> ALL($1)",
        &present,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    settings::saved(state).await;
    Ok(())
}
