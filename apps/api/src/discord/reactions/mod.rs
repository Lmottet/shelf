//! Reactions: what the bot does on its own after a message. Each is a plain
//! function from what was heard to what to do, tried in the order of
//! [`IN_ORDER`]; only the first that answers counts, so a message gets at most
//! one reply. [`react`] is the one place that carries it out.

mod greeting;
mod links;
mod markup;
mod pick;
mod random_reply;
mod repeater;
mod trigger;

pub(super) use trigger::can_match;

use crate::error::log_failure;
use std::sync::Arc;
use time::Duration;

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
    /// Add 👀 to the message.
    Eyes,
    /// Post this in the channel.
    Reply(String),
}

/// A Reaction: `None` when it has nothing to do with this message.
type Reaction = fn(&Heard) -> Option<Action>;

/// The first that applies wins.
const IN_ORDER: [Reaction; 4] = [
    greeting::greeting,
    trigger::trigger,
    repeater::repeater,
    random_reply::random_reply,
];

/// React to a new message: in a Guild with Reactions on, to a person's own
/// words only.
pub(super) async fn react(state: AppState, message: Message) {
    let Some(guild) = persons_guild(&message) else {
        return;
    };
    if !may_react(&state, guild).await {
        return;
    }
    let content = content::content(&state).await.unwrap_or_else(|error| {
        log_failure!(&error, "Discord content not read");
        Arc::default()
    });
    let heard = Heard {
        text: links::without_links(&message.content),
        guild,
        message: message.id.get(),
        content,
    };
    if let Some(action) = IN_ORDER.iter().find_map(|reaction| reaction(&heard))
        && still_may_react(&state, guild).await
    {
        carry_out(&state, message.channel_id, message.id.get(), action).await;
    }
}

/// How old an edit may be and still get 👀.
const EDIT_IS_NEWS: Duration = Duration::hours(6);

/// React to an update of a message: a person changing its text gets 👀. Discord
/// sends updates for much else, a link preview appearing for one, and dates only
/// an edit. Later updates of an edited message keep the date, so an old one is
/// left alone: it may have got nothing then, in a silence for one. Adding the
/// same reaction again changes nothing.
pub(super) async fn edited(state: AppState, message: Message) {
    let Some(guild) = persons_guild(&message) else {
        return;
    };
    let now = state.clock.now().unix_timestamp();
    let news = message
        .edited_timestamp
        .is_some_and(|at| now - at.as_secs() < EDIT_IS_NEWS.whole_seconds());
    if !news || !may_react(&state, guild).await || !still_may_react(&state, guild).await {
        return;
    }
    let (channel, id) = (message.channel_id, message.id.get());
    carry_out(&state, channel, id, Action::Eyes).await;
}

/// The Guild of a message a person wrote there themselves; `None` in a direct
/// message, for a bot or a webhook, and for what Discord writes of its own,
/// naming a thread for one.
fn persons_guild(message: &Message) -> Option<Id<GuildMarker>> {
    let written = matches!(message.kind, MessageType::Regular | MessageType::Reply);
    let own = written && !message.author.bot && message.webhook_id.is_none();
    message.guild_id.filter(|_| own)
}

/// The one gate of everything the bot does on its own after a message in a
/// Guild: its switch, and no `/shh` in force. Closed when they cannot be read.
async fn may_react(state: &AppState, guild: Id<GuildMarker>) -> bool {
    match guild_settings(state, guild).await {
        Ok(settings) => settings.is_some_and(|settings| {
            settings.reactions_enabled && !settings.is_silenced(state.clock.now())
        }),
        Err(error) => {
            log_failure!(&error, "Discord settings not read");
            false
        }
    }
}

/// Whether the database still lets the bot react here. Asked once a Reaction
/// has something to do: during a deploy the other process may have taken a
/// `/shh` or a switch-off that what is held here does not show. When it cannot
/// be asked, what [`may_react`] said stands.
async fn still_may_react(state: &AppState, guild: Id<GuildMarker>) -> bool {
    let asked = sqlx::query_scalar!(
        r#"SELECT reactions_enabled AND (silenced_until IS NULL OR silenced_until <= $2)
               AS "may!"
           FROM guilds WHERE discord_id = $1 AND left_at IS NULL"#,
        guild.get().cast_signed(),
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await;
    match asked {
        Ok(may) => may.unwrap_or(false),
        Err(error) => {
            log_failure!(&error, "Discord silence not checked again");
            true
        }
    }
}

/// Do what a Reaction decided about the message with this id.
async fn carry_out(state: &AppState, channel: Id<ChannelMarker>, message: u64, action: Action) {
    let (what, done) = match action {
        Action::Eyes => (
            "eyes",
            posts::react(state, channel, Id::new(message), "👀").await,
        ),
        Action::Reply(text) => (
            "reply",
            posts::to_channel(state, channel, &text, message).await,
        ),
    };
    if let Err(error) = done {
        // The error holds neither the text nor Discord's answer.
        log_failure!(
            &error,
            what,
            %channel,
            message_id = message,
            "Discord Reaction not carried out"
        );
    }
}
