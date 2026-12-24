//! The slash commands: the one list of them, registering it on Discord (which
//! replaces whatever was there) and answering a command someone runs.
//!
//! A handler only returns the text of its reply: sending it is done here, so
//! that no command can skip its check or notify anyone.

use std::{collections::HashMap, time::Duration};

use futures_util::future::BoxFuture;
use twilight_http::{
    api_error::ApiError as DiscordError,
    error::{Error, ErrorType},
};
use twilight_interactions::command::CreateCommand;
use twilight_model::{
    application::{
        command::Command,
        interaction::{
            Interaction, InteractionData, InteractionType, application_command::CommandData,
        },
    },
    channel::message::{AllowedMentions, MessageFlags},
    http::interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
    id::{Id, marker::GuildMarker},
};

use super::guild_settings;
use crate::state::AppState;

/// Discord's refusal of a second acknowledgement.
const ALREADY_ACKNOWLEDGED: u64 = 40060;

/// How long reading a Guild's switches may hold back an acknowledgement, which
/// Discord waits 3 seconds for.
const SWITCH_TIMEOUT: Duration = Duration::from_secs(2);

/// Who may run a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// Whoever sees it in the menu.
    Anyone,
    /// Someone whose Discord account is linked to a User.
    LinkedUser,
    /// Someone whose linked User is an Admin.
    Admin,
}

/// Which list on Discord a command is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The global list, the same everywhere.
    Global,
    /// The list of each Guild that has fun slash commands on.
    FunCommands,
}

/// What a command does in French and in English, as Discord's menu says it.
#[derive(Debug, Clone, Copy)]
pub struct Descriptions {
    pub fr: &'static str,
    pub en: &'static str,
}

/// What a command does when run: the text of the reply.
pub type Run = fn(AppState, CommandData) -> BoxFuture<'static, String>;

/// One slash command.
#[derive(Debug, Clone)]
pub struct SlashCommand {
    audience: Audience,
    menu: Menu,
    definition: Command,
    run: Run,
}

impl SlashCommand {
    /// `T` gives the name and the options; the descriptions given here replace
    /// its own. English is what Discord shows in any language but French.
    pub fn new<T: CreateCommand>(
        audience: Audience,
        menu: Menu,
        descriptions: Descriptions,
        run: Run,
    ) -> Self {
        let mut definition: Command = T::create_command().into();
        definition.description = descriptions.en.into();
        definition.description_localizations =
            Some(HashMap::from([("fr".into(), descriptions.fr.into())]));
        Self {
            audience,
            menu,
            definition,
            run,
        }
    }
}

/// Every slash command of the bot. None yet.
pub(crate) fn all() -> Vec<SlashCommand> {
    Vec::new()
}

fn definitions(state: &AppState, menu: Menu) -> Vec<Command> {
    state
        .slash_commands
        .iter()
        .filter(|command| command.menu == menu)
        .map(|command| command.definition.clone())
        .collect()
}

/// Replace the global list. Does nothing until the bot has connected.
pub(super) async fn register_global(state: AppState) {
    let Some((http, application)) = state.discord.application() else {
        return;
    };
    let _one_at_a_time = state.discord.registering.lock().await;
    let commands = definitions(&state, Menu::Global);
    let client = http.interaction(application);
    let sent = client.set_global_commands(&commands).await;
    state.discord.record_registration(None, sent.is_ok());
    if let Err(error) = sent {
        not_registered("global", &error);
    }
}

/// Replace a Guild's list with what its switches allow. Does nothing until the
/// bot has connected.
pub(super) async fn register_guild(state: AppState, guild: Id<GuildMarker>) {
    let Some((http, application)) = state.discord.application() else {
        return;
    };
    // The settings are read with the lock held, so that the last registration
    // to run sends the latest ones.
    let _one_at_a_time = state.discord.registering.lock().await;
    let settings = match guild_settings(&state, guild).await {
        Ok(Some(settings)) => settings,
        Ok(None) => {
            state.discord.record_registration(Some(guild), true);
            return;
        }
        Err(error) => {
            state.discord.record_registration(Some(guild), false);
            tracing::warn!(%error, "Discord commands not registered");
            return;
        }
    };
    let commands = if settings.commands_enabled {
        definitions(&state, Menu::FunCommands)
    } else {
        Vec::new()
    };
    let client = http.interaction(application);
    let sent = client.set_guild_commands(guild, &commands).await;
    state.discord.record_registration(Some(guild), sent.is_ok());
    if let Err(error) = sent {
        not_registered("guild", &error);
    }
}

/// Register again each list that could not be, at a connect that would not
/// otherwise: a resume brings no Guild.
pub(super) async fn register_again(state: AppState) {
    for list in state.discord.unregistered() {
        match list {
            None => register_global(state.clone()).await,
            Some(guild) => register_guild(state.clone(), guild).await,
        }
    }
}

/// Whether a Guild has fun slash commands on. Off when that cannot be told.
async fn fun_commands_on(state: &AppState, guild: Option<Id<GuildMarker>>) -> bool {
    let Some(guild) = guild else {
        return false;
    };
    let read = tokio::time::timeout(SWITCH_TIMEOUT, guild_settings(state, guild)).await;
    matches!(read, Ok(Ok(Some(settings))) if settings.commands_enabled)
}

/// twilight's errors quote Discord's answer, so only its status is told. The
/// next connect registers again.
fn not_registered(list: &'static str, error: &Error) {
    let status = status(error);
    tracing::warn!(list, ?status, "Discord commands not registered");
}

fn status(error: &Error) -> Option<u16> {
    match error.kind() {
        ErrorType::Response { status, .. } => Some(status.get()),
        _ => None,
    }
}

fn already_acknowledged(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorType::Response { error: DiscordError::General(e), .. } if e.code == ALREADY_ACKNOWLEDGED
    )
}

/// Answer a slash command; anything else, an unknown command included, is
/// ignored. It is acknowledged first: during a deploy two bots hear it, and
/// the one Discord refuses stops there.
pub(super) async fn dispatch(state: AppState, interaction: Interaction) {
    // Autocomplete carries the same data.
    if interaction.kind != InteractionType::ApplicationCommand {
        return;
    }
    let Some(InteractionData::ApplicationCommand(data)) = interaction.data else {
        return;
    };
    let commands = state.slash_commands.clone();
    let Some(command) = commands.iter().find(|c| c.definition.name == data.name) else {
        return;
    };
    let Some(http) = state.discord.http() else {
        return;
    };
    // Discord may still list a command that was switched off.
    let switched_off =
        command.menu == Menu::FunCommands && !fun_commands_on(&state, interaction.guild_id).await;
    // There are no Discord links yet, so nobody is a linked User or an Admin.
    let refused = if switched_off {
        Some(Refusal::SwitchedOff)
    } else {
        match command.audience {
            Audience::Anyone => None,
            Audience::LinkedUser | Audience::Admin => Some(Refusal::NoAccess),
        }
    };

    let client = http.interaction(interaction.application_id);
    let acknowledgement = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            // The client's default does not apply to this call.
            allowed_mentions: Some(AllowedMentions::default()),
            // A refusal is shown to its caller alone.
            flags: refused.map(|_| MessageFlags::EPHEMERAL),
            ..InteractionResponseData::default()
        }),
    };
    let acknowledged = client
        .create_response(interaction.id, &interaction.token, &acknowledgement)
        .await;
    if let Err(error) = acknowledged {
        if !already_acknowledged(&error) {
            let status = status(&error);
            tracing::warn!(?status, "Discord command not acknowledged");
        }
        return;
    }

    let reply = match refused {
        None => (command.run)(state.clone(), *data).await,
        Some(refusal) => refusal.text(interaction.locale.as_deref()).to_owned(),
    };
    let sent = client
        .update_response(&interaction.token)
        .content(Some(&reply))
        .await;
    if let Err(error) = sent {
        let status = status(&error);
        tracing::warn!(?status, "Discord command not answered");
    }
}

/// Why a command is not run.
#[derive(Clone, Copy)]
enum Refusal {
    NoAccess,
    SwitchedOff,
}

impl Refusal {
    fn text(self, locale: Option<&str>) -> &'static str {
        let french = locale == Some("fr");
        match self {
            Self::NoAccess if french => "Vous n’avez pas accès à cette commande.",
            Self::NoAccess => "You do not have access to this command.",
            Self::SwitchedOff if french => "Cette commande est désactivée dans cette Guilde.",
            Self::SwitchedOff => "This command is switched off in this Guild.",
        }
    }
}
