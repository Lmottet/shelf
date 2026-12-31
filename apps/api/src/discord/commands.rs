//! The slash commands: the one list of them, registering it on Discord (which
//! replaces whatever was there) and answering a command someone runs.
//!
//! A handler only returns the text of its reply: sending it is done here, so
//! that no command can skip its check or notify anyone. A command for a linked
//! User is handed the User it was admitted as, so it cannot be declared open to
//! anyone by mistake: the two kinds of handler are different types.

use crate::error::log_failure;
use std::{any::Any, borrow::Cow, collections::HashMap, fmt, panic, time::Duration};

use futures_util::{FutureExt, future::BoxFuture};
use tokio::time::Instant;
use twilight_http::{
    api_error::ApiError as DiscordError,
    client::InteractionClient,
    error::{Error, ErrorType},
};
use twilight_interactions::command::CreateCommand;
use twilight_model::{
    application::{
        command::{Command, CommandOptionChoice},
        interaction::{
            Interaction, InteractionData, InteractionType, application_command::CommandData,
        },
    },
    channel::message::{AllowedMentions, MessageFlags},
    http::interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
    id::{
        Id,
        marker::{GuildMarker, InteractionMarker, UserMarker},
    },
};

use super::{GuildSettings, content, guild_settings, library_commands, links, reply, silence};
use crate::{auth::Role, ids::UserId, state::AppState};

/// Discord's refusal of a second acknowledgement.
const ALREADY_ACKNOWLEDGED: u64 = 40060;

/// How long what is read before answering (a Guild's switches, the caller's
/// Discord link, suggestions) may take in all. Discord waits 3 seconds.
const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// How long a command may run before its caller is told that it failed.
const RUN_TIMEOUT: Duration = Duration::from_secs(10);

/// Which list on Discord a command is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// The global list, the same everywhere.
    Global,
    /// The list of each Guild that has fun slash commands on.
    FunCommands,
    /// The list of each Guild that has any fun switch on.
    AnyFun,
}

/// What a command does in French and in English, as Discord's menu says it.
#[derive(Debug, Clone, Copy)]
pub struct Descriptions {
    pub fr: &'static str,
    pub en: &'static str,
}

/// One use of a command, by one person.
pub struct Invocation {
    pub state: AppState,
    pub data: CommandData,
    /// The caller's Discord language.
    pub locale: Option<String>,
    /// `None` in a direct message.
    pub guild: Option<Id<GuildMarker>>,
    pub caller: Id<UserMarker>,
    /// What Discord shows for the caller.
    pub caller_name: String,
    /// The caller's Discord username, which no one else has.
    pub caller_username: String,
}

/// It names a person and what they typed.
impl fmt::Debug for Invocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invocation").finish_non_exhaustive()
    }
}

/// What a command anyone may run does: the text of the reply.
pub type Run = fn(Invocation) -> BoxFuture<'static, String>;

/// The same for a command for a linked User, given who that is.
pub type RunAs = fn(Invocation, UserId) -> BoxFuture<'static, String>;

/// What a command suggests while an option is typed: the one that is focused
/// in `data`. Discord shows the first 25.
pub type Complete = fn(Invocation) -> BoxFuture<'static, Vec<CommandOptionChoice>>;

/// The same for a command for a linked User.
pub type CompleteAs = fn(Invocation, UserId) -> BoxFuture<'static, Vec<CommandOptionChoice>>;

/// How many suggestions Discord takes.
const MOST_CHOICES: usize = 25;

/// Who may run a command, and what it then does.
#[derive(Debug, Clone, Copy)]
enum Handler {
    /// Whoever sees it in the menu.
    Anyone {
        run: Run,
        complete: Option<Complete>,
    },
    /// Someone whose Discord identity is linked to a User; with `admin`, only
    /// if that User is an Admin.
    Linked {
        admin: bool,
        run: RunAs,
        complete: Option<CompleteAs>,
        /// Whether it counts against its caller's Library command limit.
        limited: bool,
    },
}

/// One slash command.
#[derive(Debug, Clone)]
pub struct SlashCommand {
    menu: Menu,
    definition: Command,
    handler: Handler,
    /// Whether its reply is shown to its caller alone.
    private: bool,
}

/// A command anyone may run, being declared.
#[derive(Debug)]
pub struct ForAnyone(SlashCommand);

/// A command for a linked User or an Admin, being declared.
#[derive(Debug)]
pub struct ForLinked(SlashCommand);

impl SlashCommand {
    /// `T` gives the name and the options; the descriptions given here replace
    /// its own. English is what Discord shows in any language but French.
    fn declare<T: CreateCommand>(menu: Menu, descriptions: Descriptions, handler: Handler) -> Self {
        let mut definition: Command = T::create_command().into();
        definition.description = descriptions.en.into();
        definition.description_localizations =
            Some(HashMap::from([("fr".into(), descriptions.fr.into())]));
        Self {
            menu,
            definition,
            handler,
            private: false,
        }
    }

    /// A command for whoever sees it in the menu.
    pub fn anyone<T: CreateCommand>(menu: Menu, descriptions: Descriptions, run: Run) -> ForAnyone {
        let handler = Handler::Anyone {
            run,
            complete: None,
        };
        ForAnyone(Self::declare::<T>(menu, descriptions, handler))
    }

    /// A command for a linked User.
    pub fn linked<T: CreateCommand>(
        menu: Menu,
        descriptions: Descriptions,
        run: RunAs,
    ) -> ForLinked {
        Self::for_linked::<T>(menu, descriptions, run, false)
    }

    /// A command for an Admin who is linked.
    pub fn admin<T: CreateCommand>(
        menu: Menu,
        descriptions: Descriptions,
        run: RunAs,
    ) -> ForLinked {
        Self::for_linked::<T>(menu, descriptions, run, true)
    }

    fn for_linked<T: CreateCommand>(
        menu: Menu,
        descriptions: Descriptions,
        run: RunAs,
        admin: bool,
    ) -> ForLinked {
        let handler = Handler::Linked {
            admin,
            run,
            complete: None,
            limited: false,
        };
        ForLinked(Self::declare::<T>(menu, descriptions, handler))
    }

    fn suggests(&self) -> bool {
        match self.handler {
            Handler::Anyone { complete, .. } => complete.is_some(),
            Handler::Linked { complete, .. } => complete.is_some(),
        }
    }
}

impl ForAnyone {
    /// Suggest values for the options that ask for autocomplete.
    #[must_use]
    pub fn autocomplete(mut self, suggest: Complete) -> Self {
        if let Handler::Anyone { complete, .. } = &mut self.0.handler {
            *complete = Some(suggest);
        }
        self
    }

    /// Show the reply to its caller alone.
    #[must_use]
    pub fn private(mut self) -> Self {
        self.0.private = true;
        self
    }
}

impl ForLinked {
    /// Suggest values for the options that ask for autocomplete.
    #[must_use]
    pub fn autocomplete(mut self, suggest: CompleteAs) -> Self {
        if let Handler::Linked { complete, .. } = &mut self.0.handler {
            *complete = Some(suggest);
        }
        self
    }

    /// Count each run, not the suggestions, against the caller's limit on
    /// Library commands.
    #[must_use]
    pub fn limited(mut self) -> Self {
        if let Handler::Linked { limited, .. } = &mut self.0.handler {
            *limited = true;
        }
        self
    }

    /// Show the reply to its caller alone.
    #[must_use]
    pub fn private(mut self) -> Self {
        self.0.private = true;
        self
    }
}

impl From<ForAnyone> for SlashCommand {
    fn from(declared: ForAnyone) -> Self {
        declared.0
    }
}

impl From<ForLinked> for SlashCommand {
    fn from(declared: ForLinked) -> Self {
        declared.0
    }
}

/// A command this caller may run, and who they are if it asks.
#[derive(Clone, Copy)]
enum Admitted {
    Anyone {
        run: Run,
        complete: Option<Complete>,
    },
    Linked {
        user: UserId,
        run: RunAs,
        complete: Option<CompleteAs>,
        limited: bool,
    },
}

impl Admitted {
    fn run(self, invocation: Invocation) -> BoxFuture<'static, String> {
        match self {
            Self::Anyone { run, .. } => run(invocation),
            Self::Linked { run, user, .. } => run(invocation, user),
        }
    }

    /// `None` for a command that suggests nothing.
    fn suggestions(
        self,
        invocation: Invocation,
    ) -> Option<BoxFuture<'static, Vec<CommandOptionChoice>>> {
        match self {
            Self::Anyone { complete, .. } => complete.map(|complete| complete(invocation)),
            Self::Linked { complete, user, .. } => {
                complete.map(|complete| complete(invocation, user))
            }
        }
    }
}

/// Every slash command of the bot, each module giving its own.
pub(crate) fn all() -> Vec<SlashCommand> {
    [
        content::song_commands::all(),
        content::reply_commands::all(),
        silence::all(),
        vec![
            links::command(),
            links::unlink_command(),
            library_commands::owns_command(),
            library_commands::reading_command(),
            library_commands::wishlist_command(),
        ],
    ]
    .concat()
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
            log_failure!(&error, "Discord commands not registered");
            return;
        }
    };
    let commands: Vec<Command> = [Menu::FunCommands, Menu::AnyFun]
        .into_iter()
        .filter(|&menu| allows(&settings, menu))
        .flat_map(|menu| definitions(&state, menu))
        .collect();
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

/// Whether a Guild's switches put this menu's commands in its list.
fn allows(settings: &GuildSettings, menu: Menu) -> bool {
    match menu {
        Menu::Global => false,
        Menu::FunCommands => settings.commands_enabled,
        Menu::AnyFun => settings.any_fun_enabled(),
    }
}

/// Why a fun command may not run in this Guild; `None` when it may. It does
/// not when the switch cannot be read.
async fn fun_command_refusal(
    state: &AppState,
    guild: Option<Id<GuildMarker>>,
    menu: Menu,
    deadline: Instant,
) -> Option<Refusal> {
    let Some(guild) = guild else {
        return Some(Refusal::SwitchedOff);
    };
    match tokio::time::timeout_at(deadline, guild_settings(state, guild)).await {
        Ok(Ok(Some(settings))) if allows(&settings, menu) => None,
        Ok(Ok(_)) => Some(Refusal::SwitchedOff),
        Ok(Err(error)) => {
            log_failure!(&error, "Discord settings not read, command refused");
            Some(Refusal::Unreadable)
        }
        Err(_) => {
            tracing::warn!("Discord settings not read in time, command refused");
            Some(Refusal::Unreadable)
        }
    }
}

/// Whether this caller may run a command here, and as whom.
async fn admit(
    state: &AppState,
    command: &SlashCommand,
    guild: Option<Id<GuildMarker>>,
    caller: Id<UserMarker>,
    deadline: Instant,
) -> Result<Admitted, Refusal> {
    // Discord may still list a command that was switched off.
    if let menu @ (Menu::FunCommands | Menu::AnyFun) = command.menu
        && let Some(refusal) = fun_command_refusal(state, guild, menu, deadline).await
    {
        return Err(refusal);
    }
    match command.handler {
        Handler::Anyone { run, complete } => Ok(Admitted::Anyone { run, complete }),
        Handler::Linked {
            admin,
            run,
            complete,
            limited,
        } => Ok(Admitted::Linked {
            user: linked_caller(state, admin, caller, deadline).await?,
            run,
            complete,
            limited,
        }),
    }
}

/// Count a run of a limited command against its caller, unless they are over.
fn within_limit(state: &AppState, admitted: Admitted) -> Result<Admitted, Refusal> {
    if let Admitted::Linked {
        user,
        limited: true,
        ..
    } = admitted
    {
        let limiter = &state.discord.library_limiter;
        limiter
            .check(&user.get().to_string(), state.clock.now())
            .map_err(Refusal::SlowDown)?;
    }
    Ok(admitted)
}

/// The User a caller is linked to, if the command may be theirs.
async fn linked_caller(
    state: &AppState,
    admin: bool,
    caller: Id<UserMarker>,
    deadline: Instant,
) -> Result<UserId, Refusal> {
    match tokio::time::timeout_at(deadline, links::linked_user(state, caller)).await {
        Ok(Ok(Some((user, Some(role))))) if !admin || role == Role::Admin => Ok(user),
        Ok(Ok(Some(_))) => Err(Refusal::NoAccess),
        Ok(Ok(None)) => Err(Refusal::Unlinked),
        Ok(Err(error)) => {
            log_failure!(&error, "Discord link not read");
            Err(Refusal::Failed)
        }
        Err(_) => {
            tracing::warn!("Discord link not read in time");
            Err(Refusal::Failed)
        }
    }
}

/// twilight's errors quote Discord's answer, so only its status is told. The
/// next connect registers again.
fn not_registered(list: &'static str, error: &Error) {
    let status = status(error);
    // A list Discord will never take is ours to fix.
    match status {
        Some(refused @ 400..=499) if refused != 429 => tracing::error!(
            list,
            status = refused,
            error_kind = refused,
            "Discord refused the commands"
        ),
        _ => tracing::warn!(list, ?status, "Discord commands not registered"),
    }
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

/// Say that the reply is coming, and who will see it; whether Discord took it.
async fn acknowledge(
    client: &InteractionClient<'_>,
    interaction: Id<InteractionMarker>,
    token: &str,
    private: bool,
) -> bool {
    let acknowledgement = InteractionResponse {
        kind: InteractionResponseType::DeferredChannelMessageWithSource,
        data: Some(InteractionResponseData {
            // The client's default does not apply to this call.
            allowed_mentions: Some(AllowedMentions::default()),
            flags: private.then_some(MessageFlags::EPHEMERAL),
            ..InteractionResponseData::default()
        }),
    };
    let acknowledged = client
        .create_response(interaction, token, &acknowledgement)
        .await;
    if let Err(error) = &acknowledged
        && !already_acknowledged(error)
    {
        let status = status(error);
        tracing::warn!(?status, "Discord command not acknowledged");
    }
    acknowledged.is_ok()
}

/// Answer a slash command or suggest values for one of its options; anything
/// else, an unknown command included, is ignored. A command is acknowledged before it
/// runs, once who may run it is known: during a deploy two bots hear it, and the
/// one Discord refuses stops there.
pub(super) async fn dispatch(state: AppState, interaction: Interaction) {
    // Autocomplete carries the same data.
    let completing = match interaction.kind {
        InteractionType::ApplicationCommand => false,
        InteractionType::ApplicationCommandAutocomplete => true,
        _ => return,
    };
    let Some(author) = interaction.author() else {
        return;
    };
    let caller = author.id;
    let caller_name = author.global_name.as_ref().unwrap_or(&author.name).clone();
    let caller_username = author.name.clone();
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
    // Everything read before answering shares it.
    let deadline = Instant::now() + ANSWER_WITHIN;
    // Read before the acknowledgement, which fixes who sees the reply.
    let admitted = admit(&state, command, interaction.guild_id, caller, deadline).await;
    // Decided before the acknowledgement too: it is told privately. Only a
    // run counts, not what is suggested while typing.
    let admitted = match admitted {
        Ok(admitted) if !completing => within_limit(&state, admitted),
        other => other,
    };
    let invocation = Invocation {
        state: state.clone(),
        data: *data,
        locale: interaction.locale,
        guild: interaction.guild_id,
        caller,
        caller_name,
        caller_username,
    };

    let client = http.interaction(interaction.application_id);
    if completing {
        if !command.suggests() {
            return;
        }
        // Who may not run it is suggested nothing.
        let (choices, panicked) = match admitted {
            Ok(admitted) => suggest(admitted, invocation, deadline).await,
            Err(_) => (Vec::new(), None),
        };
        let suggestions = InteractionResponse {
            kind: InteractionResponseType::ApplicationCommandAutocompleteResult,
            data: Some(InteractionResponseData {
                choices: Some(choices),
                ..InteractionResponseData::default()
            }),
        };
        let sent = client
            .create_response(interaction.id, &interaction.token, &suggestions)
            .await;
        if let Err(error) = sent
            && !already_acknowledged(&error)
        {
            let status = status(&error);
            tracing::warn!(?status, "Discord suggestions not sent");
        }
        resume(panicked);
        return;
    }
    // A refusal is shown to its caller alone too.
    let private = command.private || admitted.is_err();
    if !acknowledge(&client, interaction.id, &interaction.token, private).await {
        return;
    }

    let (reply, panicked) = match admitted {
        Ok(admitted) => run(admitted, invocation).await,
        Err(refusal) => (
            refusal.text(invocation.locale.as_deref()).into_owned(),
            None,
        ),
    };
    let sent = client
        .update_response(&interaction.token)
        .content(Some(&reply))
        .await;
    if let Err(error) = sent {
        let status = status(&error);
        tracing::warn!(?status, "Discord command not answered");
    }
    resume(panicked);
}

/// Answered first; the panic is still the task's.
fn resume(panicked: Option<Box<dyn Any + Send>>) {
    if let Some(panic) = panicked {
        panic::resume_unwind(panic);
    }
}

/// The suggestions for a command, and the panic if it had one. None at all
/// after a panic, or too late for Discord to take them.
async fn suggest(
    admitted: Admitted,
    invocation: Invocation,
    deadline: Instant,
) -> (Vec<CommandOptionChoice>, Option<Box<dyn Any + Send>>) {
    let running = panic::AssertUnwindSafe(async move {
        match admitted.suggestions(invocation) {
            Some(suggestions) => suggestions.await,
            None => Vec::new(),
        }
    })
    .catch_unwind();
    match tokio::time::timeout_at(deadline, running).await {
        Ok(Ok(mut choices)) => {
            choices.truncate(MOST_CHOICES);
            (choices, None)
        }
        Ok(Err(panic)) => (Vec::new(), Some(panic)),
        Err(_) => {
            tracing::warn!("Discord suggestions took too long");
            (Vec::new(), None)
        }
    }
}

/// Run a command: its reply, and the panic if it had one. A command that
/// panics or takes too long is answered with a failure, so that its caller is
/// not left waiting.
async fn run(admitted: Admitted, invocation: Invocation) -> (String, Option<Box<dyn Any + Send>>) {
    let locale = invocation.locale.clone();
    // Nothing the command shares is read again after a panic.
    let running =
        panic::AssertUnwindSafe(async move { admitted.run(invocation).await }).catch_unwind();
    let failed = || failure_reply(locale.as_deref()).to_owned();
    match tokio::time::timeout(RUN_TIMEOUT, running).await {
        Ok(Ok(reply)) => (reply, None),
        Ok(Err(panic)) => (failed(), Some(panic)),
        Err(_) => {
            tracing::warn!("Discord command took too long");
            (failed(), None)
        }
    }
}

/// What the caller of a command that failed is told.
pub(super) fn failure_reply(locale: Option<&str>) -> &'static str {
    if reply::french(locale) {
        "La commande n’a pas marché. Réessaie."
    } else {
        "The command failed. Try again."
    }
}

/// Why a command gets no reply of its own.
#[derive(Clone, Copy)]
enum Refusal {
    NoAccess,
    /// The caller has no Discord link.
    Unlinked,
    SwitchedOff,
    /// Whether it is switched off cannot be told.
    Unreadable,
    /// Over the limit on Library commands, for this many seconds more.
    SlowDown(u64),
    Failed,
}

impl Refusal {
    /// In the apps' voice (`PRODUCT.md`, "UX Principles").
    fn text(self, locale: Option<&str>) -> Cow<'static, str> {
        let french = reply::french(locale);
        let said = match self {
            Self::NoAccess if french => "Tu n’as pas accès à cette commande.",
            Self::NoAccess => "You don’t have access to this command.",
            Self::Unlinked if french => {
                "Ton compte Discord n’est pas encore lié à Hexbound. Tape /link."
            }
            Self::Unlinked => "Your Discord account isn’t linked to Hexbound yet. Run /link.",
            Self::SwitchedOff if french => "Cette commande est désactivée dans cette guilde.",
            Self::SwitchedOff => "This command is switched off in this guild.",
            Self::Unreadable if french => {
                "On n’arrive pas à lire les réglages pour le moment. Réessaie."
            }
            Self::Unreadable => "The settings can’t be read right now. Try again.",
            Self::SlowDown(seconds) => {
                let s = if seconds == 1 { "" } else { "s" };
                return Cow::Owned(if french {
                    format!("Doucement, réessaie dans {seconds} seconde{s}.")
                } else {
                    format!("Slow down. Try again in {seconds} second{s}.")
                });
            }
            Self::Failed => failure_reply(locale),
        };
        Cow::Borrowed(said)
    }
}
