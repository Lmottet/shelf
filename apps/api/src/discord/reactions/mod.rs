//! Reactions: what the bot does on its own after a message. Each is a plain
//! function from what was heard to what to do, tried in the order of
//! [`IN_ORDER`]; only the first that answers counts, so a message gets at most
//! one reply. [`react`] is the one place that carries it out.

mod greeting;
mod links;
mod pick;
mod trigger;

use std::sync::Arc;

use twilight_model::{
    channel::{Message, message::MessageType},
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker},
    },
};

use super::{
    content::{self, Content},
    guild_settings, posts,
};
use crate::state::AppState;

/// What a Reaction is given.
struct Heard {
    /// The message, links removed.
    text: String,
    guild: Id<GuildMarker>,
    /// The message id, which seeds every choice made about it.
    message: u64,
    content: Arc<Content>,
}

/// What a Reaction does.
enum Action {
    /// Post this in the channel.
    Reply(String),
}

/// A Reaction: `None` when it has nothing to do with this message.
type Reaction = fn(&Heard) -> Option<Action>;

/// The first that applies wins.
const IN_ORDER: [Reaction; 2] = [greeting::greeting, trigger::trigger];

/// React to a new message: in a Guild with Reactions on, to a person's own
/// words only.
pub(super) async fn react(state: AppState, message: Message) {
    let Some(guild) = message.guild_id else {
        return;
    };
    // Discord writes messages of its own, naming a thread for one.
    let written = matches!(message.kind, MessageType::Regular | MessageType::Reply);
    if !written || message.author.bot || message.webhook_id.is_some() {
        return;
    }
    if !may_react(&state, guild).await {
        return;
    }
    let content = content::content(&state).await.unwrap_or_else(|error| {
        tracing::warn!(%error, "Discord content not read");
        Arc::default()
    });
    let heard = Heard {
        text: links::without_links(&message.content),
        guild,
        message: message.id.get(),
        content,
    };
    if let Some(action) = IN_ORDER.iter().find_map(|reaction| reaction(&heard)) {
        carry_out(&state, message.channel_id, message.id.get(), action).await;
    }
}

/// The one gate of everything the bot does on its own after a message in a
/// Guild: its switch, and no `/shh` in force. Closed when they cannot be read.
async fn may_react(state: &AppState, guild: Id<GuildMarker>) -> bool {
    match guild_settings(state, guild).await {
        Ok(settings) => settings.is_some_and(|settings| {
            settings.reactions_enabled && !settings.is_silenced(state.clock.now())
        }),
        Err(error) => {
            tracing::warn!(%error, "Discord settings not read");
            false
        }
    }
}

/// Do what a Reaction decided about the message with this id.
async fn carry_out(state: &AppState, channel: Id<ChannelMarker>, message: u64, action: Action) {
    let (what, done) = match action {
        Action::Reply(text) => (
            "reply",
            posts::to_channel(state, channel, &text, message).await,
        ),
    };
    if let Err(error) = done {
        // The error holds neither the text nor Discord's answer.
        tracing::warn!(what, %error, %channel, message_id = message, "Discord Reaction not carried out");
    }
}
