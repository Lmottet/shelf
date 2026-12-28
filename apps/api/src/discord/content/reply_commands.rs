//! `/cry`, `/meow` and `/fart`: each answers with one of its Command replies.

use crate::error::log_failure;
use futures_util::future::BoxFuture;
use twilight_interactions::command::CreateCommand;

use super::{CONFUSED_GIF, any_of, content};
use crate::discord::{Descriptions, Invocation, Menu, SlashCommand};

#[derive(CreateCommand)]
#[command(name = "cry", desc = "replaced by the list")]
struct Cry;

#[derive(CreateCommand)]
#[command(name = "meow", desc = "replaced by the list")]
struct Meow;

#[derive(CreateCommand)]
#[command(name = "fart", desc = "replaced by the list")]
struct Fart;

/// The commands that take replies: what an Admin may write one for.
pub(super) const COMMANDS: [(&str, Descriptions); 3] = [
    (
        Cry::NAME,
        Descriptions {
            fr: "Pleure",
            en: "Cries",
        },
    ),
    (
        Meow::NAME,
        Descriptions {
            fr: "Miaule",
            en: "Meows",
        },
    ),
    (
        Fart::NAME,
        Descriptions {
            fr: "Lâche un pet",
            en: "Farts",
        },
    ),
];

pub(crate) fn all() -> Vec<SlashCommand> {
    let [cry, meow, fart] = COMMANDS.map(|(_, does)| does);
    vec![
        SlashCommand::anyone::<Cry>(Menu::FunCommands, cry, answer).into(),
        SlashCommand::anyone::<Meow>(Menu::FunCommands, meow, answer).into(),
        SlashCommand::anyone::<Fart>(Menu::FunCommands, fart, answer).into(),
    ]
}

/// One of the replies of the command run that its Guild is shown.
fn answer(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let reply = match (used.guild, content(&used.state).await) {
            (Some(guild), Ok(content)) => {
                let shown: Vec<&str> = content
                    .command_replies
                    .iter()
                    .filter(|r| r.command == used.data.name && r.shown.in_guild(guild.get()))
                    .map(|r| r.reply.as_str())
                    .collect();
                any_of(&shown).map(|reply| (*reply).to_owned())
            }
            (_, Err(error)) => {
                log_failure!(&error, "Discord content not read");
                None
            }
            (None, Ok(_)) => None,
        };
        reply.unwrap_or_else(|| CONFUSED_GIF.to_owned())
    })
}
