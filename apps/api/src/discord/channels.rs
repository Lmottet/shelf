//! The channels of a Guild the bot can post in, asked of Discord each time:
//! channels, roles and the bot's membership all change there.

use std::{collections::HashMap, fmt};

use axum::extract::State;
use serde::Serialize;
use twilight_http::Client;
use twilight_model::{
    channel::{Channel, ChannelType},
    guild::Permissions,
    id::{Id, marker::GuildMarker},
};
use twilight_util::permission_calculator::PermissionCalculator;
use utoipa::ToSchema;

use super::guilds::DiscordId;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::GuildId,
    state::AppState,
};

/// A channel the bot can post in.
#[derive(Serialize, ToSchema)]
pub(crate) struct GuildChannel {
    /// Discord's id of the channel: digits, too large for a JSON number.
    discord_id: String,
    name: String,
}

/// List the channels of a Guild that the bot can post in.
///
/// Admin only. Asked of Discord each time: the text and announcement channels
/// the bot may both see and write in, in Discord's order.
#[utoipa::path(
    get,
    operation_id = "list_guild_channels",
    path = "/discord/guilds/{id}/channels",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Guild id")),
    responses(
        (status = 200, description = "The channels the bot can post in", body = Vec<GuildChannel>),
        (status = 404, description = "No Guild with this id", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Discord could not be asked", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<GuildId>,
) -> Result<Json<Vec<GuildChannel>>, ApiError> {
    let guild = sqlx::query_scalar!(
        r#"SELECT discord_id AS "discord_id: DiscordId" FROM guilds WHERE id = $1"#,
        id.get()
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let guild = guild
        .id()
        .ok_or_else(|| anyhow::anyhow!("a Guild is stored with id 0"))?;
    let http = state
        .discord
        .http()
        .ok_or_else(|| ApiError::Upstream("Discord: no bot token is set".into()))?;
    // One deadline over every call, shorter than the API's own: a slow
    // Discord is a 502, not our timeout.
    let asked = tokio::time::timeout(state.config.provider_timeout, ask(http, guild));
    let channels = asked
        .await
        .map_err(|_| ApiError::Upstream("Discord: no answer in time".into()))??;
    Ok(Json(channels))
}

/// twilight's errors quote Discord's answer, so only the failed call is told.
fn failed<E: fmt::Display>(call: &'static str) -> impl Fn(E) -> ApiError {
    move |_| ApiError::Upstream(format!("Discord: {call} failed"))
}

async fn ask(http: &Client, guild: Id<GuildMarker>) -> Result<Vec<GuildChannel>, ApiError> {
    let channels = async {
        let answer = http.guild_channels(guild).await;
        let answer = answer.map_err(failed("listing channels"))?;
        answer.models().await.map_err(failed("reading channels"))
    };
    let roles = async {
        let answer = http.roles(guild).await;
        let answer = answer.map_err(failed("listing roles"))?;
        answer.models().await.map_err(failed("reading roles"))
    };
    let member = async {
        let answer = http.current_user().await;
        let answer = answer.map_err(failed("asking who the bot is"))?;
        let bot = answer.model().await.map_err(failed("reading the bot"))?;
        let answer = http.guild_member(guild, bot.id).await;
        let answer = answer.map_err(failed("asking for the membership"))?;
        answer
            .model()
            .await
            .map_err(failed("reading the membership"))
    };
    let (mut channels, roles, member) = tokio::try_join!(channels, roles, member)?;

    // The role every member has carries the Guild's own id.
    let mut everyone = Permissions::empty();
    let mut own = Vec::new();
    for role in roles {
        if role.id == guild.cast() {
            everyone = role.permissions;
        } else if member.roles.contains(&role.id) {
            own.push((role.id, role.permissions));
        }
    }
    let calculator = PermissionCalculator::new(guild, member.user.id, everyone, &own);
    let can_post = |channel: &Channel| {
        let overwrites = channel.permission_overwrites.as_deref().unwrap_or_default();
        matches!(
            channel.kind,
            ChannelType::GuildText | ChannelType::GuildAnnouncement
        ) && calculator
            .clone()
            .in_channel(channel.kind, overwrites)
            .contains(Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES)
    };

    // Positions count within a category. Channels outside one come first.
    let categories: HashMap<_, _> = channels
        .iter()
        .filter(|channel| channel.kind == ChannelType::GuildCategory)
        .map(|category| (category.id, category.position))
        .collect();
    channels.retain(can_post);
    channels.sort_by_key(|channel| {
        let category = channel
            .parent_id
            .and_then(|id| Some((*categories.get(&id)?, id)));
        (category, channel.position, channel.id)
    });
    Ok(channels
        .into_iter()
        .filter_map(|channel| {
            Some(GuildChannel {
                discord_id: channel.id.to_string(),
                name: channel.name?,
            })
        })
        .collect())
}
