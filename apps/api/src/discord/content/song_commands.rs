//! `/sing` and `/songs`, on the Songs shown in the caller's Guild.

use crate::error::log_failure;
use futures_util::future::BoxFuture;
use twilight_interactions::command::{CreateCommand, DescLocalizations};
use twilight_model::application::{
    command::{CommandOptionChoice, CommandOptionChoiceValue},
    interaction::application_command::CommandOptionValue,
};

use super::{CONFUSED_GIF, any_of, content, songs::Cached};
use crate::discord::posts::MESSAGE_CHARS;
use crate::discord::reply;
use crate::discord::{Descriptions, Invocation, Menu, SlashCommand};
use crate::text::fold;

/// Room for the line saying how many names did not fit.
const LAST_LINE_CHARS: usize = 40;

#[derive(CreateCommand)]
#[command(name = "sing", desc = "replaced by the list")]
#[allow(dead_code, reason = "only its definition is used")]
struct Sing {
    #[command(autocomplete = true, desc_localizations = "song_option")]
    song: Option<String>,
}

fn song_option() -> DescLocalizations {
    DescLocalizations::new("The song to sing", [("fr", "La chanson à chanter")])
}

#[derive(CreateCommand)]
#[command(name = "songs", desc = "replaced by the list")]
struct Songs;

pub(crate) fn all() -> Vec<SlashCommand> {
    let sing = Descriptions {
        fr: "Chante une chanson",
        en: "Sings a song",
    };
    let songs = Descriptions {
        fr: "Liste les chansons",
        en: "Lists the songs",
    };
    vec![
        SlashCommand::anyone::<Sing>(Menu::FunCommands, sing, self::sing)
            .autocomplete(suggest)
            .into(),
        SlashCommand::anyone::<Songs>(Menu::FunCommands, songs, list).into(),
    ]
}

/// What `read` makes of the Songs its Guild is shown, by name. Nothing when they
/// cannot be read.
async fn with_shown<T: Default>(used: &Invocation, read: impl FnOnce(&[&Cached]) -> T) -> T {
    let Some(guild) = used.guild else {
        return T::default();
    };
    match content(&used.state).await {
        Ok(content) => {
            let shown: Vec<&Cached> = content
                .songs
                .iter()
                .filter(|song| song.shown.in_guild(guild.get()))
                .collect();
            read(&shown)
        }
        Err(error) => {
            log_failure!(&error, "Discord content not read");
            T::default()
        }
    }
}

/// The `song` option, as typed so far or in full.
fn typed(used: &Invocation) -> Option<&str> {
    let option = used.data.options.iter().find(|o| o.name == "song")?;
    match &option.value {
        CommandOptionValue::String(value) | CommandOptionValue::Focused(value, _) => Some(value),
        _ => None,
    }
}

/// The named Song, or any one when none or an unknown one is named.
fn sing(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let name = typed(&used).map(|name| name.trim().to_owned());
        let body = with_shown(&used, |shown| {
            // As the suggestions match, ignoring case and accents; of two names
            // apart only by an accent, the one typed with it.
            let named = name.as_deref().and_then(|name| {
                let (lower, folded) = (name.to_lowercase(), fold(name));
                (shown.iter().find(|song| song.name.to_lowercase() == lower))
                    .or_else(|| shown.iter().find(|song| fold(&song.name) == folded))
            });
            named
                .or_else(|| any_of(shown))
                .map(|song| song.body.clone())
        })
        .await;
        body.unwrap_or_else(|| CONFUSED_GIF.to_owned())
    })
}

/// The names holding what is typed, those starting with it first.
fn suggest(used: Invocation) -> BoxFuture<'static, Vec<CommandOptionChoice>> {
    Box::pin(async move {
        let key = fold(typed(&used).unwrap_or_default().trim());
        with_shown(&used, |shown| {
            let mut matching: Vec<(String, &str)> = shown
                .iter()
                .map(|song| (fold(&song.name), song.name.as_str()))
                .filter(|(folded, _)| folded.contains(&key))
                .collect();
            matching.sort_by_cached_key(|(folded, _)| (!folded.starts_with(&key), folded.clone()));
            matching
                .into_iter()
                .map(|(_, name)| CommandOptionChoice {
                    name: name.to_owned(),
                    name_localizations: None,
                    value: CommandOptionChoiceValue::String(name.to_owned()),
                })
                .collect()
        })
        .await
    })
}

fn list(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let french = reply::french(used.locale.as_deref());
        let list = with_shown(&used, |shown| {
            let names: Vec<&str> = shown.iter().map(|song| song.name.as_str()).collect();
            one_message(&names, french)
        })
        .await;
        if list.is_empty() {
            CONFUSED_GIF.to_owned()
        } else {
            list
        }
    })
}

/// One name a line, as many whole ones as a message holds, saying how many are
/// left out.
fn one_message(names: &[&str], french: bool) -> String {
    let whole = names.join("\n");
    if whole.chars().count() <= MESSAGE_CHARS {
        return whole;
    }
    let mut room = MESSAGE_CHARS - LAST_LINE_CHARS;
    let kept = names
        .iter()
        .take_while(|name| {
            let line = name.chars().count() + 1;
            let fits = line <= room;
            room = room.saturating_sub(line);
            fits
        })
        .count();
    let left = names.len() - kept;
    let more = if french {
        format!("… et {left} de plus")
    } else {
        format!("… and {left} more")
    };
    let mut message = names[..kept].join("\n");
    message.push('\n');
    message.push_str(&more);
    message
}
