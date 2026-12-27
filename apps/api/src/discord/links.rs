//! Discord links: whose User a Discord identity is, `/link`, and the endpoints
//! that confirm or cancel what it asked for. The signed interaction proves the
//! Discord identity, the web Session proves the User.

use axum::{extract::State, http::StatusCode};
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use time::Duration;
use twilight_interactions::command::CreateCommand;
use twilight_model::id::{Id, marker::UserMarker};
use utoipa::ToSchema;

use super::{
    commands::{self, Audience, Descriptions, Invocation, Menu, SlashCommand},
    guilds::DiscordId,
};
use crate::{
    auth::{AuthUser, Role, hash_token, random_token},
    error::{ApiError, Problem},
    extract::Json,
    ids::UserId,
    state::AppState,
};

/// How long the address `/link` gives works.
const LIFETIME: Duration = Duration::minutes(10);

/// The User a Discord identity is linked to, and their role.
pub(super) async fn linked_user(
    state: &AppState,
    discord: Id<UserMarker>,
) -> Result<Option<(UserId, Role)>, sqlx::Error> {
    let found = sqlx::query!(
        r#"SELECT u.id, u.role AS "role: Role"
           FROM discord_links l JOIN users u ON u.id = l.user_id
           WHERE l.discord_id = $1"#,
        DiscordId::from(discord) as DiscordId,
    )
    .fetch_optional(&state.db)
    .await?;
    Ok(found.map(|user| (UserId::from(user.id), user.role)))
}

#[derive(CreateCommand)]
#[command(name = "link", desc = "replaced by the list")]
struct Link;

pub(super) fn command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Lier Discord à ton compte Shelf",
        en: "Link Discord to your Shelf account",
    };
    SlashCommand::new::<Link>(Audience::Anyone, Menu::Global, descriptions, link).private()
}

fn link(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        match new_request(&used).await {
            // Between angle brackets, Discord shows no preview of it.
            Ok(address) if used.locale.as_deref() == Some("fr") => format!(
                "Ouvre cette adresse pour lier Discord à ton compte Shelf. Elle marche une \
                 seule fois, pendant 10 minutes. Ne la partage pas.\n<{address}>"
            ),
            Ok(address) => format!(
                "Open this address to link Discord to your Shelf account. It works once, for \
                 10 minutes. Don’t share it.\n<{address}>"
            ),
            Err(error) => {
                tracing::warn!(%error, "Discord Link request not created");
                commands::failed(used.locale.as_deref())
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
    sqlx::query!(
        "INSERT INTO discord_link_requests (token_hash, discord_id, discord_name, expires_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (discord_id) DO UPDATE
         SET token_hash = excluded.token_hash, discord_name = excluded.discord_name,
             expires_at = excluded.expires_at, used_at = NULL",
        hash_token(&token),
        DiscordId::from(used.caller) as DiscordId,
        used.caller_name,
        now + LIFETIME,
    )
    .execute(&state.db)
    .await?;
    let web = state.config.web_origin.origin().ascii_serialization();
    Ok(format!("{web}/link-discord#{token}"))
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
    /// The name Discord showed for whoever ran `/link`.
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
    .map_err(already_linked)?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Either side of the link is unique.
fn already_linked(error: sqlx::Error) -> ApiError {
    let broken = error.as_database_error().and_then(|e| e.constraint());
    match broken {
        Some("discord_links_pkey" | "discord_links_discord_id_key") => {
            ApiError::DiscordAlreadyLinked
        }
        _ => error.into(),
    }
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
