//! The Library commands: who owns a book (`/owns`), and what a member is
//! reading (`/reading`) or wants (`/wishlist`). Libraries are read as the API
//! reads them, and of a book only its title, Authors, year and each owner's
//! Reading status are said.

use crate::error::log_failure;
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
    commands::{self, Descriptions, Invocation, Menu, SlashCommand},
    reply,
};
use uuid::Uuid;

use crate::{
    editions::{self, Edition},
    error::ApiError,
    holders,
    ids::UserId,
    items::{self, Holding, Only, Ownership, ReadingStatus},
    libraries::{self, Library},
    state::AppState,
    typeahead, users,
};

/// How long the suggested members are held.
const HELD_FOR: Duration = Duration::minutes(1);

#[derive(CreateCommand)]
#[command(name = "owns", desc = "replaced by the list")]
#[allow(dead_code, reason = "only describes the command")]
struct Owns {
    #[command(max_length = 200, desc_localizations = "book_option")]
    book: String,
}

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

fn book_option() -> DescLocalizations {
    DescLocalizations::new("Title, author or ISBN", [("fr", "Titre, auteur ou ISBN")])
}

fn member_option() -> DescLocalizations {
    DescLocalizations::new(
        "A member (you by default)",
        [("fr", "Un membre (toi par défaut)")],
    )
}

pub(super) fn owns_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Qui a ce livre",
        en: "Who owns a book",
    };
    SlashCommand::linked::<Owns>(Menu::Global, descriptions, owns)
        .limited()
        .into()
}

pub(super) fn reading_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "Ce qu’un membre lit en ce moment",
        en: "What a member is reading",
    };
    SlashCommand::linked::<Reading>(Menu::Global, descriptions, reading)
        .autocomplete(members)
        .limited()
        .into()
}

pub(super) fn wishlist_command() -> SlashCommand {
    let descriptions = Descriptions {
        fr: "La liste d’envies d’un membre",
        en: "A member’s wishlist",
    };
    SlashCommand::linked::<Wishlist>(Menu::Global, descriptions, wishlist)
        .autocomplete(members)
        .limited()
        .into()
}

fn owns(used: Invocation, caller: UserId) -> BoxFuture<'static, String> {
    Box::pin(async move {
        let french = reply::french(used.locale.as_deref());
        owners(&used, caller, french).await.unwrap_or_else(|error| {
            log_failure!(&error, "owners not read for Discord");
            commands::failure_reply(used.locale.as_deref()).to_owned()
        })
    })
}

/// Who owns each book found, one line per Edition.
async fn owners(used: &Invocation, caller: UserId, french: bool) -> Result<String, ApiError> {
    let db = &used.state.db;
    let typed = typed(&used.data, "book").unwrap_or_default();
    // A book none of whose owners can be named is left out, and not counted.
    let mut said: HashMap<Uuid, String> = (holders::owned(db, caller, typed).await?.into_iter())
        .filter_map(|(edition, holdings)| {
            let owners: Vec<String> = (holdings.iter())
                .filter_map(|holding| owner(used, caller, holding, french))
                .collect();
            (!owners.is_empty()).then(|| (edition, owners.join(", ")))
        })
        .collect();
    let total = said.len();
    let ids: Vec<Uuid> = said.keys().copied().collect();
    let books = editions::listed(
        &mut *db.acquire().await?,
        &ids,
        editions::Order::Year,
        Some(reply::MOST_LINES),
    )
    .await?;
    let entries: Vec<(String, String)> = books
        .iter()
        .filter_map(|edition| Some((book(edition), said.remove(&edition.id())?)))
        .collect();
    Ok(match entries.as_slice() {
        [] if french => "Personne ne l’a.".to_owned(),
        [] => "Nobody has it.".to_owned(),
        entries => reply::entries(entries, total, french),
    })
}

/// `Title, Author (year)`.
fn book(edition: &Edition) -> String {
    let title = title_and_authors(edition);
    match edition.publication_year() {
        Some(year) => format!("{title} ({year})"),
        None => title,
    }
}

fn title_and_authors(edition: &Edition) -> String {
    let said: Vec<&str> = std::iter::once(edition.title())
        .chain(edition.author_names())
        .collect();
    reply::plain(&said.join(", "))
}

/// An owner and where they are in the book. `None` for someone else without a
/// display name, who is not spoken of.
fn owner(used: &Invocation, caller: UserId, holding: &Holding, french: bool) -> Option<String> {
    let own_name = (caller == holding.owner.id()).then_some(used.caller_name.as_str());
    let name = reply::plain(holding.owner.display_name().or(own_name)?);
    let status = match holding.reading_status {
        ReadingStatus::NotStarted if french => "pas commencé",
        ReadingStatus::NotStarted => "not started",
        ReadingStatus::Reading if french => "en cours",
        ReadingStatus::Reading => "reading",
        ReadingStatus::Finished if french => "terminé",
        ReadingStatus::Finished => "finished",
        ReadingStatus::Abandoned if french => "abandonné",
        ReadingStatus::Abandoned => "abandoned",
    };
    Some(format!("{name} ({status})"))
}

/// Which of a member's books a command lists.
#[derive(Clone, Copy)]
enum Shelved {
    Reading,
    Wishlist,
}

impl Shelved {
    fn picks(self) -> Only {
        match self {
            Self::Reading => Only::Status(ReadingStatus::Reading),
            Self::Wishlist => Only::Owned(Ownership::Wishlist),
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

fn reading(used: Invocation, caller: UserId) -> BoxFuture<'static, String> {
    Box::pin(answer(used, caller, Shelved::Reading))
}

fn wishlist(used: Invocation, caller: UserId) -> BoxFuture<'static, String> {
    Box::pin(answer(used, caller, Shelved::Wishlist))
}

async fn answer(used: Invocation, caller: UserId, shelved: Shelved) -> String {
    let french = reply::french(used.locale.as_deref());
    match listed(&used, caller, shelved, french).await {
        Ok(said) => said,
        Err(ApiError::NotFound) if french => {
            "Je ne trouve pas ce membre. Choisis-le dans la liste.".to_owned()
        }
        Err(ApiError::NotFound) => "I can’t find that member. Pick one from the list.".to_owned(),
        Err(error) => {
            log_failure!(&error, "Library not read for Discord");
            commands::failure_reply(used.locale.as_deref()).to_owned()
        }
    }
}

/// The answer about the member asked for; `NotFound` when the caller may see
/// no such member.
async fn listed(
    used: &Invocation,
    viewer: UserId,
    shelved: Shelved,
    french: bool,
) -> Result<String, ApiError> {
    let state = &used.state;
    let library = asked_for(state, viewer, typed(&used.data, "member")).await?;
    let editions = items::editions_on(&state.db, library.id(), shelved.picks()).await?;
    // Only the caller can lack a display name: no one else can be picked.
    let name = reply::plain(library.owner().display_name().unwrap_or(&used.caller_name));
    let lines: Vec<String> = editions.iter().map(title_and_authors).collect();
    Ok(if lines.is_empty() {
        shelved.nothing(&name, french)
    } else {
        reply::list(&shelved.heading(&name, french), &lines, french)
    })
}

/// What is in an option, typed or picked.
fn typed<'a>(data: &'a CommandData, option: &str) -> Option<&'a str> {
    let option = data.options.iter().find(|o| o.name == option)?;
    match &option.value {
        CommandOptionValue::String(value) | CommandOptionValue::Focused(value, _) => Some(value),
        _ => None,
    }
}

/// The Library of the member asked for: the caller's when none is. A
/// suggestion picked gives a User id; what is typed without picking one is
/// taken as a display name (`users::named`).
async fn asked_for(
    state: &AppState,
    viewer: UserId,
    member: Option<&str>,
) -> Result<Library, ApiError> {
    let member = member.map(str::trim).filter(|m| !m.is_empty());
    let Some(member) = member else {
        return libraries::of_owner(&state.db, viewer, viewer).await;
    };
    // Who has no name is never suggested, and has none to answer under.
    if let Ok(picked) = member.parse::<Uuid>() {
        match libraries::of_owner(&state.db, viewer, UserId::from(picked)).await {
            Ok(library) if library.is_own() || library.owner().display_name().is_some() => {
                return Ok(library);
            }
            Ok(_) | Err(ApiError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    let named = users::named(&state.db, viewer, member).await?;
    libraries::of_owner(&state.db, viewer, named.ok_or(ApiError::NotFound)?).await
}

/// The members a caller may ask about, and when they were read.
#[derive(Default)]
pub(super) struct Members(Mutex<HashMap<UserId, (OffsetDateTime, Arc<Named>)>>);

/// Each member, and their names in the same order.
struct Named {
    users: Vec<UserId>,
    names: Vec<String>,
}

impl Members {
    /// Held per caller, whose Circle they are.
    async fn of(&self, state: &AppState, caller: UserId) -> Result<Arc<Named>, ApiError> {
        let mut held = self.0.lock().await;
        let now = state.clock.now();
        if let Some((at, members)) = held.get(&caller)
            && now - *at < HELD_FOR
        {
            return Ok(members.clone());
        }
        let (users, names) = users::names(&state.db, caller)
            .await?
            .into_iter()
            .map(|user| (UserId::from(user.id), user.display_name))
            .unzip();
        let members = Arc::new(Named { users, names });
        held.insert(caller, (now, members.clone()));
        Ok(members)
    }
}

/// The members what is typed suggests (`typeahead`).
async fn suggestions(
    used: &Invocation,
    caller: UserId,
) -> Result<Vec<CommandOptionChoice>, ApiError> {
    let state = &used.state;
    let members = state.discord.members.of(state, caller).await?;
    let typed = typed(&used.data, "member").unwrap_or_default().trim();
    let found = typeahead::among(&state.db, &members.names, typed).await?;
    Ok(found
        .into_iter()
        .map(|at| CommandOptionChoice {
            name: members.names[at].clone(),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(members.users[at].get().to_string()),
        })
        .collect())
}

fn members(used: Invocation, caller: UserId) -> BoxFuture<'static, Vec<CommandOptionChoice>> {
    Box::pin(async move {
        suggestions(&used, caller).await.unwrap_or_else(|error| {
            log_failure!(&error, "Discord members not suggested");
            Vec::new()
        })
    })
}
