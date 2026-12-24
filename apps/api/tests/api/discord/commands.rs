//! The slash command menu: what the bot registers on Discord, and what it does
//! with a command someone runs.

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use shelf_api::{
    discord::{Audience, Descriptions, Intake, Menu, Run, SlashCommand},
    state::AppState,
};
use sqlx::PgPool;
use twilight_interactions::command::CreateCommand;
use twilight_model::{application::interaction::application_command::CommandData, id::Id};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path},
};

use super::{
    BOOK_GUILD, BOT, TOKEN, captured, change_guild, guild_create, guilds, guilds_table, hear,
    ready, resumed,
};
use crate::support::{Users, users_with_env};

const GLOBAL: &str = "/discord/api/v10/applications/300000000000000004/commands";

fn guild_menu(guild: &str) -> String {
    format!("/discord/api/v10/applications/{BOT}/guilds/{guild}/commands")
}

/// Discord accepting every registration.
async fn discord_takes_registrations(u: &Users) {
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&u.app.mock)
        .await;
}

/// The list each registration on `route` sent, oldest first.
async fn registered(u: &Users, route: &str) -> Vec<Value> {
    let requests = u.app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.method.as_str() == "PUT" && request.url.path() == route)
        .map(|request| request.body_json().unwrap())
        .collect()
}

/// The bot's first connection, in one Guild.
async fn connect(u: &Users) {
    hear(u, ready(&[BOOK_GUILD])).await;
    hear(u, guild_create(BOOK_GUILD, "Book Club")).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_empty_list_replaces_the_global_list_and_each_guilds(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    discord_takes_registrations(&u).await;
    connect(&u).await;

    assert_eq!(registered(&u, GLOBAL).await, [json!([])]);
    assert_eq!(registered(&u, &guild_menu(BOOK_GUILD)).await, [json!([])]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_the_global_list_is_registered_while_the_database_fails(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    discord_takes_registrations(&u).await;
    guilds_table(&pool, false).await;
    let mut intake = Intake::new(u.app.state.clone());
    intake.take(ready(&[])).expect("taken");

    let sent = async {
        while registered(&u, GLOBAL).await.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(8), sent)
        .await
        .expect("registered without the database");
}

#[derive(CreateCommand)]
#[command(name = "roll", desc = "replaced by the list")]
struct Roll;

#[derive(CreateCommand)]
#[command(name = "ping", desc = "replaced by the list")]
struct Ping;

fn says_pong(_: AppState, _: CommandData) -> BoxFuture<'static, String> {
    Box::pin(async { "pong @everyone".to_owned() })
}

fn must_not_run(_: AppState, _: CommandData) -> BoxFuture<'static, String> {
    panic!("a refused command ran")
}

fn command<T: CreateCommand>(audience: Audience, menu: Menu, run: Run) -> SlashCommand {
    let descriptions = Descriptions {
        fr: "En français",
        en: "In English",
    };
    SlashCommand::new::<T>(audience, menu, descriptions, run)
}

/// An app whose bot has these commands, its Discord taking registrations.
async fn with_commands(pool: PgPool, commands: Vec<SlashCommand>, env: &[(&str, &str)]) -> Users {
    let mut u = users_with_env(pool, env).await;
    u.app = u.app.with_commands(commands);
    discord_takes_registrations(&u).await;
    u
}

fn a_menu() -> Vec<SlashCommand> {
    vec![
        command::<Ping>(Audience::Anyone, Menu::Global, says_pong),
        command::<Roll>(Audience::Anyone, Menu::FunCommands, says_pong),
    ]
}

/// The names in each registered list, oldest first.
async fn names(u: &Users, route: &str) -> Vec<Vec<String>> {
    let lists = registered(u, route).await;
    lists
        .iter()
        .map(|list| {
            let commands = list.as_array().unwrap().iter();
            commands
                .map(|command| command["name"].as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_is_registered_in_french_and_english(pool: PgPool) {
    let u = with_commands(pool, a_menu(), &[TOKEN]).await;
    connect(&u).await;

    let global = &registered(&u, GLOBAL).await[0];
    assert_eq!(global[0]["name"], "ping");
    assert_eq!(global[0]["description"], "In English");
    assert_eq!(
        global[0]["description_localizations"],
        json!({ "fr": "En français" })
    );
    assert_eq!(names(&u, GLOBAL).await, [["ping"]]);
    assert_eq!(names(&u, &guild_menu(BOOK_GUILD)).await, [["roll"]]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_switch_change_replaces_the_guilds_list(pool: PgPool) {
    let u = with_commands(pool, a_menu(), &[TOKEN]).await;
    connect(&u).await;
    let guild = guilds(&u).await[0].clone();

    for on in [false, true] {
        let (status, body) = change_guild(&u, &guild, json!({ "commands_enabled": on })).await;
        assert_eq!(status, 200, "{body}");
    }
    let sent = names(&u, &guild_menu(BOOK_GUILD)).await;
    assert_eq!(sent, [vec!["roll"], vec![], vec!["roll"]]);

    // The channel is no switch.
    change_guild(&u, &guild, json!({ "post_channel_id": "42" })).await;
    assert_eq!(names(&u, &guild_menu(BOOK_GUILD)).await.len(), 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_switch_is_saved_when_discord_refuses_and_the_next_connect_retries(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    u.app = u.app.with_commands(a_menu());
    let refusal = ResponseTemplate::new(403)
        .set_body_json(json!({ "code": 50001, "message": "Missing Access" }));
    let refusing = Mock::given(method("PUT"))
        .respond_with(refusal)
        .mount_as_scoped(&u.app.mock)
        .await;
    // Neither failure stops the Guild from being recorded.
    connect(&u).await;
    let guild = guilds(&u).await[0].clone();
    let (status, body) = change_guild(&u, &guild, json!({ "commands_enabled": false })).await;
    assert_eq!((status, &body["commands_enabled"]), (200, &json!(false)));
    drop(refusing);
    // Forget what was refused.
    u.app.mock.reset().await;

    discord_takes_registrations(&u).await;
    connect(&u).await;
    assert_eq!(names(&u, GLOBAL).await, [["ping"]]);
    assert_eq!(names(&u, &guild_menu(BOOK_GUILD)).await, [[""; 0]]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_resume_registers_again_what_discord_refused(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    u.app = u.app.with_commands(a_menu());
    let refusing = Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(500))
        .mount_as_scoped(&u.app.mock)
        .await;
    connect(&u).await;
    drop(refusing);
    u.app.mock.reset().await;
    discord_takes_registrations(&u).await;

    hear(&u, resumed()).await;
    assert_eq!(names(&u, GLOBAL).await, [["ping"]]);
    assert_eq!(names(&u, &guild_menu(BOOK_GUILD)).await, [["roll"]]);

    // Nothing is left to retry.
    hear(&u, resumed()).await;
    assert_eq!(names(&u, GLOBAL).await.len(), 1);
    assert_eq!(names(&u, &guild_menu(BOOK_GUILD)).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_switch_is_saved_when_discord_is_slow(pool: PgPool) {
    let env = [TOKEN, ("PROVIDER_TIMEOUT_MS", "200")];
    let u = users_with_env(pool, &env).await;
    hear(&u, ready(&[])).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    u.app.mock.reset().await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(60)))
        .mount(&u.app.mock)
        .await;

    let change = change_guild(&u, &guild, json!({ "songs_enabled": true }));
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(8), change)
        .await
        .expect("answered before Discord did");
    assert_eq!((status, &body["songs_enabled"]), (200, &json!(true)));
}

const TOKEN_OF_THE_INTERACTION: &str = "interaction-token";
const ACKNOWLEDGE: &str =
    "/discord/api/v10/interactions/600000000000000001/interaction-token/callback";
const REPLY: &str =
    "/discord/api/v10/webhooks/300000000000000004/interaction-token/messages/@original";

/// Someone, unknown to Shelf, runs a slash command.
fn runs(name: &str, locale: &str) -> String {
    runs_in(BOOK_GUILD, name, locale)
}

fn runs_in(guild: &str, name: &str, locale: &str) -> String {
    let mut event = captured(include_str!("events/interaction_create.json"));
    event["d"]["guild_id"] = guild.into();
    event["d"]["token"] = TOKEN_OF_THE_INTERACTION.into();
    event["d"]["data"]["name"] = name.into();
    event["d"]["locale"] = locale.into();
    event.to_string()
}

/// Discord accepting the reply to a command, and answering the acknowledgement
/// with `acknowledgement`.
async fn discord_hears_back(u: &Users, acknowledgement: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(ACKNOWLEDGE))
        .respond_with(acknowledgement)
        .mount(&u.app.mock)
        .await;
    let message = json!({
        "id": "800000000000000001", "channel_id": "400000000000000005", "type": 0,
        "content": "", "timestamp": "2026-01-02T03:04:05.000000+00:00",
        "author": {
            "id": BOT, "username": "shelf-test", "discriminator": "0000", "avatar": null
        },
        "attachments": [], "embeds": [], "mentions": [], "mention_roles": [],
        "mention_everyone": false, "pinned": false, "tts": false, "edited_timestamp": null
    });
    Mock::given(method("PATCH"))
        .and(path(REPLY))
        .respond_with(ResponseTemplate::new(200).set_body_json(message))
        .mount(&u.app.mock)
        .await;
}

fn accepted() -> ResponseTemplate {
    ResponseTemplate::new(204)
}

/// What the bot said to Discord, in order.
async fn said(u: &Users) -> Vec<(String, String, Value)> {
    let requests = u.app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .map(|request| {
            (
                request.method.to_string(),
                request.url.path().to_owned(),
                request.body_json().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_is_acknowledged_then_answered_without_notifying_anyone(pool: PgPool) {
    let u = with_commands(pool, a_menu(), &[TOKEN]).await;
    discord_hears_back(&u, accepted()).await;
    hear(&u, runs("ping", "fr")).await;

    let said = said(&u).await;
    assert_eq!(said.len(), 2, "{said:?}");
    let (verb, route, body) = &said[0];
    assert_eq!((verb.as_str(), route.as_str()), ("POST", ACKNOWLEDGE));
    assert_eq!(
        body,
        &json!({ "type": 5, "data": { "allowed_mentions": { "parse": [] } } })
    );
    let (verb, route, body) = &said[1];
    assert_eq!((verb.as_str(), route.as_str()), ("PATCH", REPLY));
    assert_eq!(body["content"], "pong @everyone");
    assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_message_the_bot_posts_notifies_no_one(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&u.app.mock)
        .await;
    let http = u.app.state.discord.http().expect("a token is set");
    let channel = Id::new(400_000_000_000_000_005);
    http.create_message(channel)
        .content("@everyone")
        .await
        .expect("sent");

    assert_eq!(
        said(&u).await[0].2["allowed_mentions"],
        json!({ "parse": [] })
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_already_acknowledged_is_left_to_the_other_bot(pool: PgPool) {
    let commands = vec![command::<Ping>(
        Audience::Anyone,
        Menu::Global,
        must_not_run,
    )];
    let u = with_commands(pool, commands, &[TOKEN]).await;
    let taken = ResponseTemplate::new(400).set_body_json(json!({
        "code": 40060, "message": "Interaction has already been acknowledged."
    }));
    discord_hears_back(&u, taken).await;
    hear(&u, runs("ping", "fr")).await;

    assert_eq!(said(&u).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_command_is_ignored(pool: PgPool) {
    let u = with_commands(pool, a_menu(), &[TOKEN]).await;
    // One of ninie's, still in someone's menu.
    hear(&u, runs("blague", "fr")).await;

    assert_eq!(said(&u).await.len(), 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_for_a_linked_user_or_an_admin_is_refused(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    for audience in [Audience::LinkedUser, Audience::Admin] {
        for (locale, refusal) in [
            ("fr", "Vous n’avez pas accès à cette commande."),
            ("de", "You do not have access to this command."),
        ] {
            let commands = vec![command::<Ping>(audience, Menu::Global, must_not_run)];
            u.app = u.app.with_commands(commands);
            u.app.mock.reset().await;
            discord_hears_back(&u, accepted()).await;
            hear(&u, runs("ping", locale)).await;

            let said = said(&u).await;
            // Only the caller sees it.
            assert_eq!(said[0].2["data"]["flags"], 64, "{audience:?}");
            assert_eq!(said[1].2["content"], refusal, "{audience:?}");
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_switched_off_fun_command_does_not_run(pool: PgPool) {
    let commands = vec![command::<Roll>(
        Audience::Anyone,
        Menu::FunCommands,
        must_not_run,
    )];
    let u = with_commands(pool, commands, &[TOKEN]).await;
    connect(&u).await;
    let guild = guilds(&u).await[0].clone();
    let (status, body) = change_guild(&u, &guild, json!({ "commands_enabled": false })).await;
    assert_eq!(status, 200, "{body}");

    // Discord may still list the command.
    for (locale, refusal) in [
        ("fr", "Cette commande est désactivée dans cette Guilde."),
        ("en-US", "This command is switched off in this Guild."),
    ] {
        u.app.mock.reset().await;
        discord_hears_back(&u, accepted()).await;
        hear(&u, runs("roll", locale)).await;

        let said = said(&u).await;
        assert_eq!(said[0].2["data"]["flags"], 64);
        assert_eq!(said[1].2["content"], refusal);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_fun_command_asks_to_try_again_when_the_switch_cannot_be_read(pool: PgPool) {
    let commands = vec![command::<Roll>(
        Audience::Anyone,
        Menu::FunCommands,
        must_not_run,
    )];
    let u = with_commands(pool.clone(), commands, &[TOKEN]).await;
    discord_hears_back(&u, accepted()).await;
    guilds_table(&pool, false).await;
    hear(&u, runs("roll", "en-US")).await;

    let said = said(&u).await;
    assert_eq!(said[0].2["data"]["flags"], 64);
    assert_eq!(
        said[1].2["content"],
        "The settings cannot be read right now. Try again."
    );
}

fn panics(_: AppState, _: CommandData) -> BoxFuture<'static, String> {
    Box::pin(async { panic!("a command failed") })
}

fn never_ends(_: AppState, _: CommandData) -> BoxFuture<'static, String> {
    Box::pin(std::future::pending())
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_that_panics_is_answered_with_a_failure(pool: PgPool) {
    let commands = vec![command::<Ping>(Audience::Anyone, Menu::Global, panics)];
    let u = with_commands(pool, commands, &[TOKEN]).await;
    discord_hears_back(&u, accepted()).await;
    // Unlike `hear`, the intake logs the panic as it does live.
    let mut intake = Intake::new(u.app.state.clone());
    intake.take(runs("ping", "fr")).expect("taken");
    intake.finish().await;

    assert_eq!(
        said(&u).await[1].2["content"],
        "La commande a échoué. Réessayez."
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_command_that_never_ends_is_answered_with_a_failure(pool: PgPool) {
    let commands = vec![command::<Ping>(Audience::Anyone, Menu::Global, never_ends)];
    let u = with_commands(pool, commands, &[TOKEN]).await;
    discord_hears_back(&u, accepted()).await;
    hear(&u, runs("ping", "en-US")).await;

    assert_eq!(
        said(&u).await[1].2["content"],
        "The command failed. Try again."
    );
}
