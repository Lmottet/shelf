//! The slash commands: the one list of them, registering it on Discord (which
//! replaces whatever was there) and answering a command someone runs.
//!
//! A handler only returns the text of its reply: sending it is done here, so
//! that no command can skip its check or notify anyone.

use std::collections::HashMap;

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
    if let Err(error) = client.set_global_commands(&commands).await {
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
        Ok(None) => return,
        Err(error) => {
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
    if let Err(error) = client.set_guild_commands(guild, &commands).await {
        not_registered("guild", &error);
    }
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
    // There are no Discord links yet, so nobody is a linked User or an Admin.
    let allowed = match command.audience {
        Audience::Anyone => true,
        Audience::LinkedUser | Audience::Admin => false,
    };

    let client = http.interaction(interaction.application_id);
    let acknowledgement = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            // The client's default does not apply to this call.
            allowed_mentions: Some(AllowedMentions::default()),
            // A refusal is shown to its caller alone.
            flags: (!allowed).then_some(MessageFlags::EPHEMERAL),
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

    let reply = if allowed {
        (command.run)(state.clone(), *data).await
    } else {
        refusal(interaction.locale.as_deref()).to_owned()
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

fn refusal(locale: Option<&str>) -> &'static str {
    if locale == Some("fr") {
        "Vous n’avez pas accès à cette commande."
    } else {
        "You do not have access to this command."
    }
}
