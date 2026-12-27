//! The Library commands, `/reading` and `/wishlist`: what a member is reading
//! or wants. Libraries are read as the API reads them, with the caller's User
//! as viewer, and only a book's title and Authors are said.

use std::{collections::HashMap, sync::Arc};

use futures_util::future::BoxFuture;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;
use twilight_interactions::command::{CreateCommand, DescLocalizations};
use twilight_model::application::{
    command::{CommandOptionChoice, CommandOptionChoiceValue},
    interaction::application_command::{CommandData, CommandOptionValue},
};

use super::{
    commands::{self, Audience, Descriptions, Invocation, Menu, SlashCommand},
    reply,
};
use crate::{
    error::ApiError,
    ids::{LibraryId, UserId},
    items::{self, LibraryItemView, Ownership, ReadingStatus},
    libraries::{self, Library, Scope},
    state::AppState,
    typeahead,
};

/// How long the suggested members are held.
const HELD_FOR: Duration = Duration::minutes(1);

#[derive(CreateCommand)]
#[command(name = "reading", desc = "replaced by the list")]
#[allow(dead_code, reason = "only describes the command")]
struct Reading {
    #[command(autocomplete = true, desc_localizations = "member_option")]
    member: Option<String>,
}

#[derive(CreateCommand)]
#[command(name = "wishlist", desc = "replaced by the list")]
#[allow(dead_code, reason = "only describes the command")]
struct Wishlist {
    #[command(autocomplete = true, desc_localizations = "member_option")]
    member: Option<String>,
}

fn member_option() -> DescLocalizations {
    DescLocalizations::new(
        "A member (you by default)",
        [("fr", "Un membre (toi par défaut)")],
    )
}

pub(super) fn reading_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Ce qu’un membre lit en ce moment",
        en: "What a member is reading",
    };
    SlashCommand::new::<Reading>(Audience::LinkedUser, Menu::Global, descriptions, reading)
        .autocomplete(members)
        .limited()
}

pub(super) fn wishlist_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "La liste d’envies d’un membre",
        en: "A member’s wishlist",
    };
    SlashCommand::new::<Wishlist>(Audience::LinkedUser, Menu::Global, descriptions, wishlist)
        .autocomplete(members)
        .limited()
}

/// Which of a member's books a command lists.
#[derive(Clone, Copy)]
enum Shelved {
    Reading,
    Wishlist,
}

impl Shelved {
    fn holds(self, item: &LibraryItemView) -> bool {
        match self {
            Self::Reading => item.reading_status() == ReadingStatus::Reading,
            Self::Wishlist => item.ownership() == Ownership::Wishlist,
        }
    }

    fn heading(self, name: &str, french: bool) -> String {
        match self {
            Self::Reading if french => format!("{name} lit en ce moment\u{202f}:"),
            Self::Reading => format!("{name} is reading:"),
            Self::Wishlist if french => format!("{name} a sur sa liste d’envies\u{202f}:"),
            Self::Wishlist => format!("{name}’s wishlist:"),
        }
    }

    fn nothing(self, name: &str, french: bool) -> String {
        match self {
            Self::Reading if french => format!("{name} ne lit rien en ce moment."),
            Self::Reading => format!("{name} isn’t reading anything right now."),
            Self::Wishlist if french => format!("{name} n’a rien sur sa liste d’envies."),
            Self::Wishlist => format!("{name} has nothing on their wishlist."),
        }
    }
}

fn reading(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(answer(used, Shelved::Reading))
}

fn wishlist(used: Invocation) -> BoxFuture<'static, String> {
    Box::pin(answer(used, Shelved::Wishlist))
}

async fn answer(used: Invocation, shelved: Shelved) -> String {
    let french = reply::french(used.locale.as_deref());
    match listed(&used, shelved, french).await {
        Ok(said) => said,
        Err(ApiError::NotFound) if french => {
            "Je ne trouve pas ce membre. Choisis-le dans la liste.".to_owned()
        }
        Err(ApiError::NotFound) => "I can’t find that member. Pick one from the list.".to_owned(),
        Err(error) => {
            tracing::warn!(%error, "Library not read for Discord");
            commands::failed(used.locale.as_deref())
        }
    }
}

/// The answer about the member asked for; `NotFound` when the caller may see
/// no such member.
async fn listed(used: &Invocation, shelved: Shelved, french: bool) -> Result<String, ApiError> {
    let state = &used.state;
    // Always there for a command for a linked User.
    let viewer = used.user.ok_or(ApiError::NotFound)?;
    let library = asked_for(state, viewer, typed(&used.data)).await?;
    let view = items::viewed(&state.db, viewer, library.id()).await?;
    // Only the caller can lack a display name: no one else can be picked.
    let name = reply::plain(
        library
            .owner()
            .display_name()
            .unwrap_or(&used.caller_name),
    );
    let lines: Vec<String> = view
        .items()
        .iter()
        .filter(|item| shelved.holds(item))
        .map(|item| {
            let edition = item.edition();
            let said: Vec<&str> = std::iter::once(edition.title())
                .chain(edition.author_names())
                .collect();
            reply::plain(&said.join(", "))
        })
        .collect();
    Ok(if lines.is_empty() {
        shelved.nothing(&name, french)
    } else {
        reply::list(&shelved.heading(&name, french), &lines, french)
    })
}

/// What is in the `member` option, typed or picked.
fn typed(data: &CommandData) -> Option<&str> {
    let member = data.options.iter().find(|o| o.name == "member")?;
    match &member.value {
        CommandOptionValue::String(value) | CommandOptionValue::Focused(value, _) => Some(value),
        _ => None,
    }
}

/// The Library of the member asked for: the caller's when none is. A
/// suggestion picked gives a User id; what is typed without picking one is
/// taken as a whole display name, whatever its case.
async fn asked_for(
    state: &AppState,
    viewer: UserId,
    member: Option<&str>,
) -> Result<Library, ApiError> {
    let member = member.map(str::trim).filter(|m| !m.is_empty());
    let Some(member) = member else {
        let own = libraries::read(&state.db, viewer, Scope::Own).await?;
        return own.into_iter().next().ok_or(ApiError::NotFound);
    };
    let name = member.to_lowercase();
    let mut all = visible_and_own(state, viewer).await?;
    let found = all
        .iter()
        .position(|l| l.owner_id().get().to_string() == member)
        .or_else(|| {
            all.iter().position(|l| {
                l.owner()
                    .display_name()
                    .is_some_and(|n| n.to_lowercase() == name)
            })
        })
        .ok_or(ApiError::NotFound)?;
    Ok(all.swap_remove(found))
}

/// Every Library the caller may see in the directory, and their own.
async fn visible_and_own(state: &AppState, viewer: UserId) -> Result<Vec<Library>, ApiError> {
    let mut all = libraries::read(&state.db, viewer, Scope::Directory).await?;
    if !all.iter().any(|l| l.owner_id() == viewer) {
        all.extend(libraries::read(&state.db, viewer, Scope::Own).await?);
    }
    Ok(all)
}

/// Someone a caller may ask about.
struct Member {
    user: UserId,
    name: String,
    /// The name as names are matched (`typeahead`).
    key: String,
}

/// The members suggested to each caller, and when they were read.
#[derive(Default)]
pub(super) struct Members(Mutex<HashMap<UserId, (OffsetDateTime, Arc<[Member]>)>>);

impl Members {
    async fn of(&self, state: &AppState, viewer: UserId) -> Result<Arc<[Member]>, ApiError> {
        let now = state.clock.now();
        if let Some((at, members)) = self.0.lock().await.get(&viewer)
            && now - *at < HELD_FOR
        {
            return Ok(members.clone());
        }
        let named: Vec<(UserId, String)> = visible_and_own(state, viewer)
            .await?
            .iter()
            .filter_map(|l| Some((l.owner_id(), l.owner().display_name()?.to_owned())))
            .collect();
        let names: Vec<String> = named.iter().map(|(_, name)| name.clone()).collect();
        let keys = typeahead::keys(&state.db, &names).await?;
        let mut members: Vec<Member> = named
            .into_iter()
            .zip(keys)
            .map(|((user, name), key)| Member { user, name, key })
            .collect();
        members.sort_by(|a, b| (&a.key, &a.name).cmp(&(&b.key, &b.name)));
        let members: Arc<[Member]> = members.into();
        self.0.lock().await.insert(viewer, (now, members.clone()));
        Ok(members)
    }
}

/// The members whose name holds what is typed, those starting with it first.
async fn suggestions(used: &Invocation) -> Result<Vec<CommandOptionChoice>, ApiError> {
    let state = &used.state;
    let viewer = used.user.ok_or(ApiError::NotFound)?;
    let members = state.discord.members.of(state, viewer).await?;
    let typed = typed(&used.data).unwrap_or_default().trim();
    let key = if typed.is_empty() {
        String::new()
    } else {
        let typed = [typed.to_owned()];
        let key = typeahead::keys(&state.db, &typed).await?.pop();
        // What nothing is left of would suggest everyone.
        match key.filter(|key| !key.is_empty()) {
            Some(key) => key,
            None => return Ok(Vec::new()),
        }
    };
    let mut matching: Vec<&Member> = members.iter().filter(|m| m.key.contains(&key)).collect();
    // Stable: alphabetical within each.
    matching.sort_by_key(|m| !m.key.starts_with(&key));
    Ok(matching
        .into_iter()
        .map(|m| CommandOptionChoice {
            name: m.name.clone(),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(m.user.get().to_string()),
        })
        .collect())
}

fn members(used: Invocation) -> BoxFuture<'static, Vec<CommandOptionChoice>> {
    Box::pin(async move {
        suggestions(&used).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "Discord members not suggested");
            Vec::new()
        })
    })
}
