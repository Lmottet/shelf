//! Posting a message in a channel.

use serde_json::json;
use twilight_http::{Client, Error};
use twilight_model::{
    channel::message::AllowedMentions,
    id::{Id, marker::ChannelMarker},
};

/// Post `content` once: sent again with the same `nonce`, Discord answers with
/// the message it already has. It notifies nobody.
pub(super) async fn post(
    http: &Client,
    channel: Id<ChannelMarker>,
    content: &str,
    nonce: u64,
) -> Result<(), Error> {
    // twilight has no `enforce_nonce`, so the whole body is written here: the
    // client's default mentions do not apply to it.
    let body = json!({
        "content": content,
        "nonce": nonce,
        "enforce_nonce": true,
        "allowed_mentions": AllowedMentions::default(),
    })
    .to_string();
    http.create_message(channel)
        .payload_json(body.as_bytes())
        .await?;
    Ok(())
}
