//! Discord links: whose User a Discord identity is, `/link` and `/unlink`, and
//! the endpoints that confirm or cancel what `/link` asked for and that read or
//! remove one's own link. The signed interaction proves the Discord identity,
//! the web Session proves the User.

use crate::error::log_failure;
use axum::{extract::State, http::StatusCode};
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::Duration;
use twilight_interactions::command::CreateCommand;
use twilight_model::id::{Id, marker::UserMarker};
use utoipa::ToSchema;

use super::{
    commands::{self, Descriptions, Invocation, Menu, SlashCommand},
    guilds::DiscordId,
    reply,
};
use crate::{
    auth::{AuthUser, Role, hash_token, random_token},
    error::{ApiError, Problem, on_constraints},
    extract::Json,
    ids::UserId,
    state::AppState,
};

/// How long the address `/link` gives works.
const LIFETIME: Duration = Duration::minutes(10);

/// The User a Discord identity is linked to, their role (none for a disabled
/// User, who may run nothing).
pub(super) async fn linked_user(
    state: &AppState,
    discord: Id<UserMarker>,
) -> Result<Option<(UserId, Option<Role>)>, sqlx::Error> {
    let found = sqlx::query!(
        r#"SELECT u.id, u.role AS "role: Role",
                  u.disabled_at IS NOT NULL AS "disabled!"
           FROM discord_links l JOIN users u ON u.id = l.user_id
           WHERE l.discord_id = $1"#,
        DiscordId::from(discord) as DiscordId,
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(found.map(|user| (UserId::from(user.id), (!user.disabled).then_some(user.role))))
}

#[derive(CreateCommand)]
#[command(name = "link", desc = "replaced by the list")]
struct Link;

pub(super) fn command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Lier Discord à ton compte Hexbound",
        en: "Link Discord to your Hexbound account",
    };
    SlashCommand::anyone::<Link>(Menu::Global, descriptions, link)
        .private()
        .into()
}

fn link(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        match new_request(&used).await {
            // Between angle brackets, Discord shows no preview of it.
            Ok(address) if reply::french(used.locale.as_deref()) => format!(
                "Ouvre ce lien pour lier Discord à ton compte Hexbound. Il marche une \
                 seule fois, pendant 10 minutes. Ne le partage pas.\n<{address}>"
            ),
            Ok(address) => format!(
                "Open this address to link Discord to your Hexbound account. It works once, for \
                 10 minutes. Don’t share it.\n<{address}>"
            ),
            Err(error) => {
                log_failure!(&error, "Discord Link request not created");
                commands::failure_reply(used.locale.as_deref()).to_owned()
            }
        }
    })
}

/// Ask to link the caller: the address to confirm it at. It replaces the one
/// they were waiting on. Only the token's hash is stored.
async fn new_request(used: &Invocation) -> Result<String, sqlx::Error> {
    let state = &used.state;
    let token = random_token();
    let now = state.clock.now();
    sqlx::query!(
        "DELETE FROM discord_link_requests WHERE expires_at <= $1",
        now
    )
    .execute(&state.db)
    .await?;
    // Anyone may show anyone's name: the username says who this is.
    let name = if used.caller_name == used.caller_username {
        used.caller_username.clone()
    } else {
        format!("{} ({})", used.caller_name, used.caller_username)
    };
    sqlx::query!(
        "INSERT INTO discord_link_requests (token_hash, discord_id, discord_name, expires_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (discord_id) DO UPDATE
         SET token_hash = excluded.token_hash, discord_name = excluded.discord_name,
             expires_at = excluded.expires_at, used_at = NULL",
        hash_token(&token),
        DiscordId::from(used.caller) as DiscordId,
        name,
        now + LIFETIME,
    )
    .execute(&state.db)
    .await?;
    let web = state.config.web_origin.origin().ascii_serialization();
    Ok(format!("{web}/link-discord#{token}"))
}

#[derive(CreateCommand)]
#[command(name = "unlink", desc = "replaced by the list")]
struct Unlink;

pub(super) fn unlink_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Délier Discord de ton compte Hexbound",
        en: "Unlink Discord from your Hexbound account",
    };
    SlashCommand::linked::<Unlink>(Menu::Global, descriptions, unlink)
        .private()
        .into()
}

fn unlink(invocation: Invocation, user: UserId) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let french = reply::french(invocation.locale.as_deref());
        // Removed meanwhile, the link is gone all the same.
        match remove(&invocation.state, user).await {
            Ok(_) if french => "Ton compte Discord n’est plus lié à Hexbound.".to_owned(),
            Ok(_) => "Your Discord account is no longer linked to Hexbound.".to_owned(),
            Err(error) => {
                log_failure!(&error, "Discord link not removed");
                commands::failure_reply(invocation.locale.as_deref()).to_owned()
            }
        }
    })
}

/// Remove a User's Discord link inside the caller's transaction.
pub(crate) async fn remove_in(tx: &mut PgConnection, user: UserId) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM discord_links WHERE user_id = $1", user.get())
        .execute(tx)
        .await?;
    Ok(())
}

/// Remove a User's Discord link; whether they had one.
async fn remove(state: &AppState, user: UserId) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!("DELETE FROM discord_links WHERE user_id = $1", user.get())
        .execute(&state.db)
        .await?;
    Ok(done.rows_affected() > 0)
}

/// One's own Discord link.
#[derive(Serialize, ToSchema)]
pub(crate) struct DiscordLink {
    /// The name Discord showed when it was linked, then the username if that
    /// differs.
    discord_name: String,
}

/// The signed-in User's Discord link.
///
/// Only its name, as it was when the link was confirmed.
#[utoipa::path(
    get,
    operation_id = "get_own_discord_link",
    path = "/me/discord-link",
    tag = "discord",
    responses(
        (status = 200, description = "The link", body = DiscordLink),
        (status = 404, description = "There is no Discord link", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<DiscordLink>, ApiError> {
    let link = sqlx::query_as!(
        DiscordLink,
        "SELECT discord_name FROM discord_links WHERE user_id = $1",
        user.id.get(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(link))
}

/// Remove the signed-in User's Discord link.
///
/// Both sides may then be linked again.
#[utoipa::path(
    delete,
    operation_id = "delete_own_discord_link",
    path = "/me/discord-link",
    tag = "discord",
    responses(
        (status = 204, description = "Unlinked"),
        (status = 404, description = "There is no Discord link", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<StatusCode, ApiError> {
    if !remove(&state, user.id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The token of a Link request, sent in the body so that it reaches no URL or
/// log.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct LinkRequestToken {
    token: String,
}

/// What confirming a Link request would link.
#[derive(Serialize, ToSchema)]
pub(crate) struct LinkRequestPreview {
    /// The name Discord showed for whoever ran `/link`, then their username
    /// if that differs.
    discord_name: String,
    /// Whether the signed-in User already has a Discord link.
    user_linked: bool,
    /// Whether the Discord identity is already linked to a User.
    discord_linked: bool,
}

/// Say who a Link request is from.
///
/// Also whether either side is already linked. The request stays as it is.
#[utoipa::path(
    post,
    operation_id = "preview_discord_link",
    path = "/discord/link-requests/preview",
    tag = "discord",
    request_body = LinkRequestToken,
    responses(
        (status = 200, description = "The request waiting to be confirmed", body = LinkRequestPreview),
        (status = 404, description = "No such request: expired, used, replaced or cancelled", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn preview(
    user: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<LinkRequestToken>,
) -> Result<Json<LinkRequestPreview>, ApiError> {
    let preview = sqlx::query_as!(
        LinkRequestPreview,
        r#"SELECT r.discord_name,
                  EXISTS (SELECT 1 FROM discord_links WHERE user_id = $3) AS "user_linked!",
                  EXISTS (SELECT 1 FROM discord_links l WHERE l.discord_id = r.discord_id)
                      AS "discord_linked!"
           FROM discord_link_requests r
           WHERE r.token_hash = $1 AND r.used_at IS NULL AND r.expires_at > $2"#,
        hash_token(&request.token),
        state.clock.now(),
        user.id.get(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(preview))
}

/// Link the signed-in User to the Discord identity that asked.
///
/// The request is used up. One User has one Discord identity and the other way
/// round.
#[utoipa::path(
    post,
    operation_id = "confirm_discord_link",
    path = "/discord/link-requests/confirm",
    tag = "discord",
    request_body = LinkRequestToken,
    responses(
        (status = 204, description = "Linked"),
        (status = 404, description = "No such request: expired, used, replaced or cancelled", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The User or the Discord identity is already linked (`discord_already_linked`); the request stays", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn confirm(
    user: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<LinkRequestToken>,
) -> Result<StatusCode, ApiError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    let asked = sqlx::query!(
        r#"UPDATE discord_link_requests SET used_at = $2
           WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2
           RETURNING discord_id AS "discord_id: DiscordId", discord_name"#,
        hash_token(&request.token),
        now,
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    sqlx::query!(
        "INSERT INTO discord_links (user_id, discord_id, discord_name, created_at)
         VALUES ($1, $2, $3, $4)",
        user.id.get(),
        asked.discord_id as DiscordId,
        asked.discord_name,
        now,
    )
    .execute(&mut *tx)
    .await
    // Either side of the link is unique.
    .map_err(on_constraints(
        ["discord_links_pkey", "discord_links_discord_id_key"],
        ApiError::DISCORD_ALREADY_LINKED,
    ))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cancel a Link request.
///
/// Its address works no more.
#[utoipa::path(
    post,
    operation_id = "cancel_discord_link",
    path = "/discord/link-requests/cancel",
    tag = "discord",
    request_body = LinkRequestToken,
    responses(
        (status = 204, description = "Cancelled"),
        (status = 404, description = "No such request: expired, used, replaced or cancelled", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn cancel(
    _: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<LinkRequestToken>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM discord_link_requests
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > $2",
        hash_token(&request.token),
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
