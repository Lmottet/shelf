//! Discord links: `/link`, confirming or cancelling what it asked for, and what
//! a linked User may then run.

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use shelf_api::discord::{Invocation, Menu, SlashCommand, UserId};
use sqlx::PgPool;
use time::Duration;
use twilight_interactions::command::CreateCommand;
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};

use super::{
    TOKEN,
    commands::{accepted, admins, discord_hears_back, of_linked, runs, said, types},
    hear,
};
use crate::support::{Users, api, users_with_env};

/// The Discord identity in the captured interaction.
pub(super) const SOMEONE: &str = "200000000000000002";
pub(super) const ANOTHER: &str = "200000000000000009";

/// `event`, from another Discord identity.
pub(super) fn from(identity: &str, event: &str) -> String {
    let mut event: Value = serde_json::from_str(event).unwrap();
    event["d"]["member"]["user"]["id"] = identity.into();
    event.to_string()
}

/// What the bot answered `event` with, and whether the answer was private.
pub(super) async fn answer(u: &Users, event: String) -> (String, bool) {
    u.app.mock.reset().await;
    discord_hears_back(u, accepted()).await;
    hear(u, event).await;
    let said = said(u).await;
    let content = said[1].2["content"].as_str().unwrap().to_owned();
    (content, said[0].2["data"]["flags"] == 64)
}

/// Run `/link` as `identity`: the token of the address the bot gave.
async fn asks_to_link(u: &Users, identity: &str) -> String {
    let (reply, private) = answer(u, from(identity, &runs("link", "en-US"))).await;
    assert!(private, "{reply}");
    let (_, rest) = reply.split_once("/link-discord#").expect("an address");
    rest.strip_suffix('>').expect("no preview").to_owned()
}

/// `preview`, `confirm` or `cancel` a Link request, without the request id a
/// Problem carries.
async fn request(u: &Users, action: &str, token: &str, bearer: Option<&str>) -> (u16, Value) {
    let path = format!("/discord/link-requests/{action}");
    let body = Some(json!({ "token": token }));
    let (status, mut body) = api(&u.app, "POST", &path, bearer, body).await;
    if let Some(body) = body.as_object_mut() {
        body.remove("request_id");
    }
    (status, body)
}

async fn preview(u: &Users, token: &str, bearer: &str) -> Value {
    let (status, body) = request(u, "preview", token, Some(bearer)).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// Link `identity` to the User signed in with `bearer`.
pub(super) async fn link(u: &Users, identity: &str, bearer: &str) {
    let token = asks_to_link(u, identity).await;
    let (status, body) = request(u, "confirm", &token, Some(bearer)).await;
    assert_eq!(status, 204, "{body}");
}

/// `/link`'s event from a caller Discord names so.
fn named(global_name: Option<&str>, username: &str) -> String {
    let mut event: Value = serde_json::from_str(&runs("link", "en-US")).unwrap();
    event["d"]["member"]["user"]["global_name"] = global_name.into();
    event["d"]["member"]["user"]["username"] = username.into();
    event.to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_request_shows_the_username_behind_a_name_that_differs_from_it(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    for (global_name, username, shown) in [
        (Some("bob"), "mallory", "bob (mallory)"),
        (Some("mallory"), "mallory", "mallory"),
        (None, "mallory", "mallory"),
    ] {
        let (reply, _) = answer(&u, named(global_name, username)).await;
        let (_, rest) = reply.split_once("/link-discord#").expect("an address");
        let token = rest.trim_end_matches('>');
        assert_eq!(preview(&u, token, &u.ann).await["discord_name"], shown);
    }
}

async fn assert_gone(u: &Users, token: &str) {
    for action in ["preview", "confirm", "cancel"] {
        let (status, body) = request(u, action, token, Some(&u.bob)).await;
        assert_eq!(
            (status, &body["code"]),
            (404, &json!("not_found")),
            "{action}"
        );
    }
}

async fn linked(pool: &PgPool) -> Vec<(i64, String, String)> {
    sqlx::query_as(
        "SELECT l.discord_id, l.discord_name, u.email::text
         FROM discord_links l JOIN users u ON u.id = l.user_id ORDER BY l.discord_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn link_answers_privately_with_an_address_that_confirms_once(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    let (reply, private) = answer(&u, runs("link", "fr")).await;
    assert!(private);
    let french = "Ouvre ce lien pour lier Discord à ton compte Hexbound.";
    assert!(reply.starts_with(french), "{reply}");
    let token = asks_to_link(&u, SOMEONE).await;

    // Only its hash is stored.
    let hashed: bool = sqlx::query_scalar(
        "SELECT token_hash = sha256(convert_to($1, 'UTF8')) FROM discord_link_requests",
    )
    .bind(&token)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(hashed);

    assert_eq!(
        preview(&u, &token, &u.ann).await,
        json!({ "discord_name": "Someone (someone)", "user_linked": false, "discord_linked": false })
    );
    let (status, body) = request(&u, "confirm", &token, Some(&u.ann)).await;
    assert_eq!(status, 204, "{body}");
    let ann = (
        SOMEONE.parse().unwrap(),
        "Someone (someone)".to_owned(),
        "ann@example.com".to_owned(),
    );
    assert_eq!(linked(&pool).await, [ann]);
    assert_gone(&u, &token).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_request_that_expired_was_replaced_or_cancelled_is_gone(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    assert_gone(&u, "never-given").await;

    let replaced = asks_to_link(&u, SOMEONE).await;
    let cancelled = asks_to_link(&u, SOMEONE).await;
    assert_gone(&u, &replaced).await;
    let (status, body) = request(&u, "cancel", &cancelled, Some(&u.ann)).await;
    assert_eq!(status, 204, "{body}");
    assert_gone(&u, &cancelled).await;

    let expired = asks_to_link(&u, SOMEONE).await;
    u.app
        .clock
        .advance(Duration::minutes(10) - Duration::SECOND);
    preview(&u, &expired, &u.ann).await;
    u.app.clock.advance(Duration::SECOND);
    assert_gone(&u, &expired).await;
    assert_eq!(linked(&pool).await, []);

    // The next /link purges what expired.
    asks_to_link(&u, ANOTHER).await;
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM discord_link_requests")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(waiting, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_link_request_needs_a_signed_in_user(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    let token = asks_to_link(&u, SOMEONE).await;
    for action in ["preview", "confirm", "cancel"] {
        let (status, _) = request(&u, action, &token, None).await;
        assert_eq!(status, 401, "{action}");
    }
    preview(&u, &token, &u.ann).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_and_a_discord_identity_are_linked_once(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;

    // The identity is taken, then Ann is.
    for (identity, bearer, user_linked, discord_linked) in [
        (SOMEONE, &u.bob, false, true),
        (ANOTHER, &u.ann, true, false),
    ] {
        let token = asks_to_link(&u, identity).await;
        let seen = preview(&u, &token, bearer).await;
        assert_eq!(seen["user_linked"], user_linked);
        assert_eq!(seen["discord_linked"], discord_linked);
        let (status, body) = request(&u, "confirm", &token, Some(bearer)).await;
        assert_eq!(
            (status, &body["code"]),
            (409, &json!("discord_already_linked"))
        );
        // Refused, the request is not used up.
        preview(&u, &token, bearer).await;
    }
    assert_eq!(linked(&pool).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_removed_users_identity_may_link_another(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    let (_, me) = api(&u.app, "GET", "/me", Some(&u.ann), None).await;
    let path = format!("/users/{}", me["id"].as_str().unwrap());
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");

    assert_eq!(linked(&pool).await, []);
    link(&u, SOMEONE, &u.bob).await;
}

#[derive(CreateCommand)]
#[command(name = "ping", desc = "replaced by the list")]
struct Ping;

fn says_user(_: Invocation, user: UserId) -> BoxFuture<'static, String> {
    Box::pin(async move { user.get().to_string() })
}

fn must_not_run(_: Invocation, _: UserId) -> BoxFuture<'static, String> {
    panic!("a refused command ran")
}

fn for_a_linked_user(run: shelf_api::discord::RunAs) -> Vec<SlashCommand> {
    vec![of_linked::<Ping>(Menu::Global, run).into()]
}

fn for_an_admin(run: shelf_api::discord::RunAs) -> Vec<SlashCommand> {
    vec![admins::<Ping>(Menu::Global, run).into()]
}

async fn id_of(u: &Users, bearer: &str) -> String {
    let (_, me) = api(&u.app, "GET", "/me", Some(bearer), None).await;
    me["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unlinked_caller_is_told_to_run_link(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    for commands in [for_a_linked_user, for_an_admin] {
        u.app = u.app.with_commands(commands(must_not_run));
        for (locale, refusal) in [
            (
                "fr",
                "Ton compte Discord n’est pas encore lié à Hexbound. Tape /link.",
            ),
            (
                "de",
                "Your Discord account isn’t linked to Hexbound yet. Run /link.",
            ),
        ] {
            let told = answer(&u, runs("ping", locale)).await;
            assert_eq!(told, (refusal.to_owned(), true), "{locale}");
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_linked_user_runs_their_commands_and_only_an_admin_the_admins(pool: PgPool) {
    let mut u = users_with_env(pool.clone(), &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    link(&u, ANOTHER, &u.admin).await;
    let ann = id_of(&u, &u.ann).await;
    let admin = id_of(&u, &u.admin).await;

    u.app = u.app.with_commands(for_a_linked_user(says_user));
    assert_eq!(answer(&u, runs("ping", "fr")).await, (ann, false));

    u.app = u.app.with_commands(for_an_admin(says_user));
    let by_admin = answer(&u, from(ANOTHER, &runs("ping", "fr"))).await;
    assert_eq!(by_admin, (admin, false));
    let refused = "You don’t have access to this command.".to_owned();
    assert_eq!(answer(&u, runs("ping", "en-US")).await, (refused, true));

    // A link that cannot be read lets no one through.
    sqlx::query("ALTER TABLE discord_links RENAME TO gone")
        .execute(&pool)
        .await
        .unwrap();
    let failed = "The command failed. Try again.".to_owned();
    assert_eq!(answer(&u, runs("ping", "en-US")).await, (failed, true));
}

fn suggests_the_user(_: Invocation, user: UserId) -> BoxFuture<'static, Vec<CommandOptionChoice>> {
    Box::pin(async move {
        let id = user.get().to_string();
        vec![CommandOptionChoice {
            name: id.clone(),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(id),
        }]
    })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_linked_user_is_given_suggestions(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    let commands = vec![
        of_linked::<Ping>(Menu::Global, must_not_run)
            .autocomplete(suggests_the_user)
            .into(),
    ];
    u.app = u.app.with_commands(commands);
    u.app.mock.reset().await;
    discord_hears_back(&u, accepted()).await;
    hear(&u, types("ping")).await;

    let choices = &said(&u).await[0].2["data"]["choices"];
    assert_eq!(choices[0]["value"], id_of(&u, &u.ann).await);
}

/// `GET` or `DELETE /me/discord-link`: the status, and the body without the
/// request id a Problem carries.
async fn own_link(u: &Users, method: &str, bearer: Option<&str>) -> (u16, Value) {
    let (status, mut body) = api(&u.app, method, "/me/discord-link", bearer, None).await;
    if let Some(body) = body.as_object_mut() {
        body.remove("request_id");
    }
    (status, body)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_reads_and_removes_their_own_link(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    let (status, body) = own_link(&u, "GET", Some(&u.ann)).await;
    assert_eq!((status, &body["code"]), (404, &json!("not_found")));

    link(&u, SOMEONE, &u.ann).await;
    let read = own_link(&u, "GET", Some(&u.ann)).await;
    assert_eq!(read, (200, json!({ "discord_name": "Someone (someone)" })));

    let (status, body) = own_link(&u, "DELETE", Some(&u.ann)).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(linked(&pool).await, []);
    for method in ["GET", "DELETE"] {
        let (status, body) = own_link(&u, method, Some(&u.ann)).await;
        assert_eq!((status, &body["code"]), (404, &json!("not_found")));
    }
    // Both sides are free again.
    link(&u, SOMEONE, &u.bob).await;
    link(&u, ANOTHER, &u.ann).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn ones_own_link_needs_a_signed_in_user_and_is_no_one_elses(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    for method in ["GET", "DELETE"] {
        let (status, _) = own_link(&u, method, None).await;
        assert_eq!(status, 401, "{method}");
        let (status, body) = own_link(&u, method, Some(&u.bob)).await;
        assert_eq!((status, &body["code"]), (404, &json!("not_found")));
    }
    assert_eq!(linked(&pool).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn unlink_removes_the_callers_link_and_answers_privately(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    link(&u, ANOTHER, &u.bob).await;

    let told = answer(&u, runs("unlink", "fr")).await;
    let french = "Ton compte Discord n’est plus lié à Hexbound.";
    assert_eq!(told, (french.to_owned(), true));
    let left: Vec<i64> = linked(&pool).await.into_iter().map(|link| link.0).collect();
    assert_eq!(left, [ANOTHER.parse::<i64>().unwrap()]);

    // Once unlinked, as anyone never linked.
    let told = answer(&u, runs("unlink", "en-US")).await;
    let unlinked = "Your Discord account isn’t linked to Hexbound yet. Run /link.";
    assert_eq!(told, (unlinked.to_owned(), true));

    let told = answer(&u, from(ANOTHER, &runs("unlink", "en-US"))).await;
    let english = "Your Discord account is no longer linked to Hexbound.";
    assert_eq!(told, (english.to_owned(), true));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_disabled_user_is_refused_their_commands(pool: PgPool) {
    let mut u = users_with_env(pool, &[TOKEN]).await;
    link(&u, SOMEONE, &u.ann).await;
    let ann = id_of(&u, &u.ann).await;
    let path = format!("/users/{ann}/disabled");
    let (status, _) = api(&u.app, "PUT", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);

    u.app = u.app.with_commands(for_a_linked_user(must_not_run));
    let refused = "You don’t have access to this command.".to_owned();
    assert_eq!(answer(&u, runs("ping", "en-US")).await, (refused, true));

    // The link was kept.
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204);
    u.app = u.app.with_commands(for_a_linked_user(says_user));
    assert_eq!(answer(&u, runs("ping", "en-US")).await, (ann, false));
}
