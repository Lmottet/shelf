//! Messages the bot posts on its own. It knows nothing of what is posted: the
//! feature decides what and when. A timed post takes its claim and only then
//! calls [`to_post_channel`]; a Reaction answers where it was, with [`to_channel`].

use crate::error::log_failure;
use serde_json::json;
use sha2::{Digest, Sha256};
use twilight_http::{error::ErrorType, request::channel::reaction::RequestReactionType};
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker},
};

use super::settings;
use crate::{error::Cause, state::AppState};

/// What one Discord message holds, in characters.
pub(crate) const MESSAGE_CHARS: usize = 2000;

/// Why nothing was posted. Never carries the text, nor what Discord answered,
/// which may quote it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NotPosted {
    #[error("no bot token is set")]
    NoBot,
    #[error("the bot is not in the Guild, or it has no channel for timed posts")]
    NoChannel,
    #[error("the Guild settings could not be read")]
    Settings(#[from] sqlx::Error),
    #[error("Discord refused the message with status {0}")]
    Refused(u16),
    #[error("Discord did not take the message")]
    Unanswered,
}

impl Cause for NotPosted {
    fn kind(&self) -> String {
        match self {
            Self::NoBot => "no_bot".into(),
            Self::NoChannel => "no_channel".into(),
            Self::Settings(e) => e.kind(),
            Self::Refused(status) => format!("discord:{status}"),
            Self::Unanswered => "unanswered".into(),
        }
    }

    /// A 400 is of what we send, not of the channel. A 401 is not counted: the
    /// post is tried again every few minutes, which would use up the month's
    /// error reports, and the gateway reports a refused token.
    fn expected(&self) -> bool {
        match self {
            Self::Settings(e) => e.expected(),
            Self::Refused(status) => *status != 400,
            Self::NoBot | Self::NoChannel | Self::Unanswered => true,
        }
    }

    fn detail(&self) -> String {
        match self {
            Self::Settings(e) => format!("{self}: {e}"),
            _ => self.to_string(),
        }
    }
}

/// A claim's key as Discord's nonce: the same parts give the same one.
pub(crate) fn nonce(parts: &[&[u8]]) -> u64 {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    let mut first = [0; 8];
    first.copy_from_slice(&hash.finalize()[..8]);
    u64::from_be_bytes(first)
}

impl NotPosted {
    /// Whether Discord may have the message all the same: it was not heard
    /// from, or said it failed after it may have taken it.
    pub(crate) fn may_have_arrived(&self) -> bool {
        matches!(self, Self::Unanswered | Self::Refused(500..))
    }

    /// Whether nothing was posted and it may be later: the only case where a
    /// claim is given back without risking a second message. A refusal of the
    /// channel is not tried again.
    pub(crate) fn can_be_sent_later(&self) -> bool {
        matches!(
            self,
            Self::NoBot | Self::Settings(_) | Self::Refused(401 | 429)
        )
    }
}

/// Post `text` once in the Guild's channel for timed posts, notifying nobody.
///
/// Discord drops a second message with the `nonce` of one it has taken in the
/// past few minutes. So a send that may or may not have arrived is sent again
/// at once, with the same nonce, and never later: it cannot post twice. Nonces
/// are the bot's across all Guilds, so one must tell the Guilds apart.
///
/// The error is [`may_have_arrived`](NotPosted::may_have_arrived) if any try
/// was, whatever the last one got.
pub(crate) async fn to_post_channel(
    state: &AppState,
    guild: Id<GuildMarker>,
    text: &str,
    nonce: u64,
) -> Result<(), NotPosted> {
    let channel = settings::post_channel(state, guild)
        .await?
        .ok_or(NotPosted::NoChannel)?;
    let mut doubt = None;
    // Within seconds of each other, so well within what Discord remembers.
    let wait = state.config.provider_timeout;
    for pause in [Some(wait / 8), Some(wait / 2), None] {
        let error = match to_channel(state, channel, text, nonce).await {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };
        if !error.may_have_arrived() {
            let Some(doubt) = doubt else {
                return Err(error);
            };
            // The caller is told of the doubt, so this one is logged here.
            log_failure!(&error, %guild, "Discord did not take a post sent again");
            return Err(doubt);
        }
        let Some(pause) = pause else {
            doubt = Some(error);
            break;
        };
        log_failure!(&error, %guild, "Discord post not confirmed, sending again");
        doubt = Some(error);
        tokio::time::sleep(pause).await;
    }
    Err(doubt.unwrap_or(NotPosted::Unanswered))
}

/// Post `text` once in this channel, notifying nobody: the one place a message
/// is written.
pub(super) async fn to_channel(
    state: &AppState,
    channel: Id<ChannelMarker>,
    text: &str,
    nonce: u64,
) -> Result<(), NotPosted> {
    let http = state.discord.http().ok_or(NotPosted::NoBot)?;
    // Written whole: twilight cannot ask for the nonce to be enforced, and
    // adds no default to a body it is given.
    let body = json!({
        "content": text,
        "nonce": nonce.to_string(),
        "enforce_nonce": true,
        "allowed_mentions": { "parse": [] },
    })
    .to_string();
    let sending = http.create_message(channel).payload_json(body.as_bytes());
    taken(state, sending).await
}

/// Add this emoji to a message, as the bot. Adding it again changes nothing.
pub(super) async fn react(
    state: &AppState,
    channel: Id<ChannelMarker>,
    message: Id<MessageMarker>,
    emoji: &str,
) -> Result<(), NotPosted> {
    let http = state.discord.http().ok_or(NotPosted::NoBot)?;
    let emoji = RequestReactionType::Unicode { name: emoji };
    taken(state, http.create_reaction(channel, message, &emoji)).await
}

/// Whether Discord takes this request in time.
async fn taken<T>(
    state: &AppState,
    request: impl IntoFuture<Output = Result<T, twilight_http::Error>>,
) -> Result<(), NotPosted> {
    match tokio::time::timeout(state.config.provider_timeout, request).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => Err(match error.kind() {
            ErrorType::Response { status, .. } => NotPosted::Refused(status.get()),
            // After one 401 the client sends nothing more.
            ErrorType::Unauthorized => NotPosted::Refused(401),
            _ => NotPosted::Unanswered,
        }),
        Err(_) => Err(NotPosted::Unanswered),
    }
}
