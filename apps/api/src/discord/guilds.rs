//! Guilds: the Discord servers the bot is in, or has been in. The bot writes
//! them from gateway events; Admins list them.

use axum::extract::State;
use serde::Serialize;
use time::OffsetDateTime;
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{auth::AdminUser, error::ApiError, extract::Json, ids::GuildId, state::AppState};

/// A Discord server the bot is in, or has been in, with its settings.
#[derive(Serialize, ToSchema)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one independent switch per column and per field on the wire"
)]
pub(crate) struct Guild {
    id: Uuid,
    /// Discord's id of the server: digits, too large for a JSON number.
    discord_id: String,
    name: String,
    /// Whether fun slash commands are on.
    commands_enabled: bool,
    reactions_enabled: bool,
    birthdays_enabled: bool,
    songs_enabled: bool,
    /// Discord's id of the channel for timed posts, if one is chosen.
    post_channel_id: Option<String>,
    /// When the bot was removed; null while it is in the Guild.
    #[serde(with = "time::serde::rfc3339::option")]
    left_at: Option<OffsetDateTime>,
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
    let guilds = sqlx::query_as!(
        Guild,
        r#"SELECT id, discord_id::text AS "discord_id!", name, commands_enabled,
                  reactions_enabled, birthdays_enabled, songs_enabled,
                  post_channel_id::text AS post_channel_id, left_at
           FROM guilds
           ORDER BY left_at IS NOT NULL, lower(name), id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(guilds))
}

/// Discord ids use the whole `u64` range on the wire, but stay far below
/// `i64::MAX` (they are timestamps); Postgres has no unsigned type.
fn stored(id: Id<GuildMarker>) -> i64 {
    id.get().cast_signed()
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
        stored(discord_id),
        name,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

pub(super) async fn renamed(
    state: &AppState,
    discord_id: Id<GuildMarker>,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE guilds SET name = $2, updated_at = $3 WHERE discord_id = $1 AND name <> $2",
        stored(discord_id),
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
        stored(discord_id),
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok(())
}

/// The bot is in the `present` Guilds and no other.
pub(super) async fn left_all_but(
    state: &AppState,
    present: &[Id<GuildMarker>],
) -> Result<(), sqlx::Error> {
    let present: Vec<i64> = present.iter().copied().map(stored).collect();
    sqlx::query!(
        "UPDATE guilds SET left_at = $2, updated_at = $2
         WHERE left_at IS NULL AND discord_id <> ALL($1)",
        &present,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok(())
}
