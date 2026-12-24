//! The bot's health probe, for an external monitor. Render's own check stays on
//! `/healthz`: a bot that lost Discord must never restart the API.

use axum::extract::State;
use serde::Serialize;
use time::Duration;
use utoipa::ToSchema;

use crate::{
    auth::Public,
    error::{ApiError, Problem},
    extract::Json,
    state::AppState,
};

/// How long the bot may be disconnected before the probe fails. A reconnect or
/// a short Discord outage is not worth an alert.
const TOLERATED_OUTAGE: Duration = Duration::minutes(5);

#[derive(Serialize, ToSchema)]
pub(crate) struct BotHealth {
    status: &'static str,
}

/// Discord bot probe.
///
/// DB-free: never touches Postgres. Fails once the bot has been disconnected
/// from Discord for more than 5 minutes, counted from startup when it never
/// connected. An API with no bot token has no bot to lose.
#[utoipa::path(
    get,
    path = "/healthz/bot",
    tag = "ops",
    responses(
        (status = 200, description = "No bot is configured, or it is connected or was within the last 5 minutes", body = BotHealth),
        (status = 503, description = "The bot has been disconnected for more than 5 minutes (`bot_disconnected`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn bot_health(
    _: Public,
    State(state): State<AppState>,
) -> Result<Json<BotHealth>, ApiError> {
    // Without a token the connection counts as down since startup.
    let lost = state.discord.http().is_some()
        && state
            .discord
            .down_for()
            .is_some_and(|down| down > TOLERATED_OUTAGE);
    if lost {
        return Err(ApiError::BotDisconnected);
    }
    Ok(Json(BotHealth { status: "ok" }))
}
