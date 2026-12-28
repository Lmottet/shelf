//! `/shh`: Reactions stop in the Guild for 8 hours, until an Admin ends it.

use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path_regex},
};

use super::{
    BOOK_GUILD, TOKEN, captured, change_guild,
    commands::{
        accepted, connect, discord_hears_back, discord_takes_registrations, guild_menu, registered,
        runs,
    },
    guilds, hear,
    reactions::edited_ago,
};
use crate::support::{Users, api, users_with_env};

const MESSAGES: &str = "/discord/api/v10/channels/400000000000000001/messages";

/// Whether a message edited now gets the eyes.
async fn watches(u: &Users) -> bool {
    let before = eyes(u).await;
    let event = edited_ago(u, Duration::ZERO);
    hear(u, event.to_string()).await;
    eyes(u).await > before
}

async fn eyes(u: &Users) -> usize {
    let requests = u.app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.url.path().contains("/reactions/"))
        .count()
}

/// The bot in one Guild with Reactions on, Discord taking what it posts.
async fn reacting(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    listening(&u).await;
    discord_takes_registrations(&u).await;
    connect(&u).await;
    switch(&u, json!({ "reactions_enabled": true })).await;
    u
}

/// Discord taking the messages and the interaction replies.
async fn listening(u: &Users) {
    Mock::given(method("POST"))
        .and(path_regex("/messages$"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&u.app.mock)
        .await;
    discord_hears_back(u, accepted()).await;
}

async fn switch(u: &Users, change: Value) {
    let guild = guilds(u).await[0].clone();
    let (status, body) = change_guild(u, &guild, change).await;
    assert_eq!(status, 200, "{body}");
}

/// Someone runs `/shh`, in this Discord language.
async fn shh(u: &Users, locale: &str) {
    hear(u, runs("shh", locale)).await;
}

/// What the bot last answered a command.
async fn answer(u: &Users) -> String {
    let requests = u.app.mock.received_requests().await.unwrap();
    // A reply replaces the acknowledgement; not every request has a body.
    let reply = requests
        .iter()
        .rfind(|request| request.method.as_str() == "PATCH")
        .expect("answered");
    let body: Value = reply.body_json().unwrap();
    body["content"].as_str().expect("a text").to_owned()
}

/// Whether a greeting said now is echoed.
async fn reacts(u: &Users) -> bool {
    let before = posts(u).await;
    let mut event = captured(include_str!("events/message_create.json"));
    event["d"]["content"] = "salut".into();
    hear(u, event.to_string()).await;
    posts(u).await > before
}

async fn posts(u: &Users) -> usize {
    let requests = u.app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.method.as_str() == "POST" && request.url.path() == MESSAGES)
        .count()
}

async fn silenced_until(u: &Users) -> Option<OffsetDateTime> {
    guilds(u).await[0]["silenced_until"]
        .as_str()
        .map(|at| OffsetDateTime::parse(at, &Rfc3339).unwrap())
}

async fn end_silence(u: &Users, token: Option<&str>, id: &str) -> (u16, Value) {
    let path = format!("/discord/guilds/{id}/silence");
    let (status, body) = api(&u.app, "DELETE", &path, token, None).await;
    (status, body)
}

/// The names in the Guild's menu as last registered.
async fn menu(u: &Users) -> Vec<String> {
    let sent = registered(u, &guild_menu(BOOK_GUILD)).await;
    let commands = sent.last().expect("registered").as_array().unwrap();
    commands
        .iter()
        .map(|command| command["name"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn shh_stops_reactions_for_eight_hours_and_not_the_commands(pool: PgPool) {
    let u = reacting(pool).await;
    assert!(reacts(&u).await);
    assert!(watches(&u).await);

    let used_at = u.app.clock.now();
    shh(&u, "en-US").await;
    assert_eq!(answer(&u).await, "I’ll keep quiet for 8 hours.");
    let until = silenced_until(&u).await.expect("silent");
    assert!((until - used_at - Duration::hours(8)).abs() < Duration::seconds(1));

    assert!(!reacts(&u).await);
    assert!(!watches(&u).await);
    hear(&u, runs("songs", "en-US")).await;
    assert_eq!(answer(&u).await, super::CONFUSED);

    u.app
        .clock
        .advance(Duration::hours(8) - Duration::seconds(1));
    assert!(!reacts(&u).await);
    u.app.clock.advance(Duration::seconds(1));
    assert!(reacts(&u).await);
    assert!(watches(&u).await);
    assert_eq!(silenced_until(&u).await, None);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn shh_again_restarts_the_eight_hours(pool: PgPool) {
    let u = reacting(pool).await;
    shh(&u, "fr").await;
    assert_eq!(answer(&u).await, "Je me tais pendant 8 heures.");

    u.app.clock.advance(Duration::hours(7));
    shh(&u, "fr").await;
    u.app.clock.advance(Duration::hours(2));
    assert!(!reacts(&u).await);
    u.app.clock.advance(Duration::hours(6));
    assert!(reacts(&u).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn shh_is_in_the_menu_wherever_any_fun_switch_is_on(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    listening(&u).await;
    discord_takes_registrations(&u).await;
    connect(&u).await;
    switch(&u, json!({ "commands_enabled": false })).await;
    assert_eq!(menu(&u).await, [""; 0]);

    // Discord may still list it.
    shh(&u, "en-US").await;
    assert_eq!(
        answer(&u).await,
        "This command is switched off in this guild."
    );
    assert_eq!(silenced_until(&u).await, None);

    for on in ["reactions_enabled", "birthdays_enabled", "songs_enabled"] {
        switch(&u, json!({ (on): true })).await;
        assert_eq!(menu(&u).await, ["shh"], "{on}");
        shh(&u, "en-US").await;
        assert_eq!(answer(&u).await, "I’ll keep quiet for 8 hours.", "{on}");
        switch(&u, json!({ (on): false })).await;
    }

    switch(&u, json!({ "commands_enabled": true })).await;
    let names = menu(&u).await;
    assert_eq!(names.last().map(String::as_str), Some("shh"));
    assert!(names.iter().any(|name| name == "sing"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_ends_a_silence(pool: PgPool) {
    let u = reacting(pool).await;
    shh(&u, "en-US").await;
    assert!(!reacts(&u).await);
    let id = guilds(&u).await[0]["id"].as_str().unwrap().to_owned();

    assert_eq!(end_silence(&u, None, &id).await.0, 401);
    assert_eq!(end_silence(&u, Some(&u.ann), &id).await.0, 403);
    assert!(!reacts(&u).await);

    assert_eq!(end_silence(&u, Some(&u.admin), &id).await.0, 204);
    assert_eq!(silenced_until(&u).await, None);
    assert!(reacts(&u).await);
    // Ending no silence is not an error.
    assert_eq!(end_silence(&u, Some(&u.admin), &id).await.0, 204);

    let unknown = "01936f7e-0000-7000-8000-000000000999";
    let (status, body) = end_silence(&u, Some(&u.admin), unknown).await;
    assert_eq!((status, &body["code"]), (404, &json!("not_found")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_silence_taken_by_another_process_stops_reactions_at_once(pool: PgPool) {
    let u = reacting(pool.clone()).await;
    assert!(reacts(&u).await && watches(&u).await);

    // Behind what this process holds, as during a deploy.
    sqlx::query("UPDATE guilds SET silenced_until = 'infinity'")
        .execute(&pool)
        .await
        .unwrap();

    assert!(!reacts(&u).await);
    assert!(!watches(&u).await);
}
