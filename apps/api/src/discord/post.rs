//! Posting in a Guild's channel, for whatever feature has something to say
//! there. Nobody is ever mentioned.

use std::error::Error as _;

use serde::Serialize;
use twilight_http::{Error, error::ErrorType, request::Request, routing::Route};
use twilight_model::{
    channel::{Message, message::AllowedMentions},
    id::{Id, marker::ChannelMarker},
};
use uuid::Uuid;

use super::guilds::DiscordId;
use crate::state::AppState;

/// What became of a message.
pub(crate) enum Posted {
    Sent,
    /// The bot has left the Guild, or no channel is chosen.
    Nowhere,
    /// Discord answered with this status that it will not take it: the channel
    /// is unusable.
    Refused(u16),
    /// Discord certainly did not take it, and may later: it could not be
    /// reached, answered a server error or refused the token.
    NotTaken,
    /// No answer to go by: it may have been posted.
    Unknown,
}

/// The body of Discord's "create message". Written out here because twilight
/// has no `enforce_nonce`.
#[derive(Serialize)]
struct Body<'a> {
    content: &'a str,
    nonce: &'a str,
    /// A second message with this nonce, shortly after, is not posted.
    enforce_nonce: bool,
    allowed_mentions: AllowedMentions,
}

/// Post `text`, at most 2000 characters, in the channel of `guild`. `nonce`, at
/// most 25 characters, names this message.
///
/// An error is from before anything was sent.
pub(crate) async fn post_in_guild(
    state: &AppState,
    guild: Uuid,
    text: &str,
    nonce: &str,
) -> Result<Posted, sqlx::Error> {
    let Some(http) = state.discord.http() else {
        return Ok(Posted::NotTaken);
    };
    let channel = sqlx::query_scalar!(
        r#"SELECT post_channel_id AS "channel: DiscordId" FROM guilds
           WHERE id = $1 AND left_at IS NULL"#,
        guild,
    )
    .fetch_optional(&state.db)
    .await?;
    let Some(channel) = channel.flatten().and_then(DiscordId::id::<ChannelMarker>) else {
        return Ok(Posted::Nowhere);
    };
    Ok(send(http, channel, text, nonce).await)
}

async fn send(
    http: &twilight_http::Client,
    channel: Id<ChannelMarker>,
    text: &str,
    nonce: &str,
) -> Posted {
    let body = Body {
        content: text,
        nonce,
        enforce_nonce: true,
        allowed_mentions: AllowedMentions::default(),
    };
    let route = Route::CreateMessage {
        channel_id: channel.get(),
    };
    let request = match Request::builder(&route).json(&body).build() {
        Ok(request) => request,
        Err(error) => return failed(&error),
    };
    match http.request::<Message>(request).await {
        Ok(_) => Posted::Sent,
        Err(error) => failed(&error),
    }
}

/// twilight's errors quote Discord's answer, so they are sorted, never logged.
fn failed(error: &Error) -> Posted {
    match error.kind() {
        ErrorType::Response { status, .. } if status.get() >= 500 || status.get() == 401 => {
            Posted::NotTaken
        }
        ErrorType::Response { status, .. } => Posted::Refused(status.get()),
        // A failed answer that is not Discord's JSON: a proxy's error page. A
        // successful one is never read.
        ErrorType::Parsing { .. } | ErrorType::Unauthorized => Posted::NotTaken,
        // The same kind covers a connection lost once the message was sent.
        ErrorType::RequestError
            if error
                .source()
                .and_then(|source| source.downcast_ref::<hyper_util::client::legacy::Error>())
                .is_some_and(hyper_util::client::legacy::Error::is_connect) =>
        {
            Posted::NotTaken
        }
        _ => Posted::Unknown,
    }
}
