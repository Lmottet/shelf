//! What Discord receives about a Meeting: tests set `Clock`, run what is due,
//! and read the requests the mock server got.

use serde_json::{Value, json};
use shelf_api::{
    discord::{guild_settings, handle_event},
    timer,
};
use sqlx::PgPool;
use time::{OffsetDateTime, macros::datetime};
use twilight_model::id::Id;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path as at},
};

use super::{create, path, pushes::NOW};
use crate::support::*;

/// After anything a test does at [`NOW`].
const LATER: OffsetDateTime = datetime!(2030-03-01 13:00 UTC);
const BOT: (&str, &str) = ("DISCORD_BOT_TOKEN", "test-token");
const BOOK_GUILD: &str = "100000000000000001";
const CHESS_GUILD: &str = "100000000000000003";
const BOOK_CHANNEL: &str = "400000000000000001";
const CHESS_CHANNEL: &str = "400000000000000002";

/// The usual cast on an app with a bot, signed in at [`NOW`].
async fn club(pool: PgPool) -> Users {
    club_with_env(pool, &[BOT]).await
}

async fn club_with_env(pool: PgPool, env: &[(&str, &str)]) -> Users {
    let app = TestApp::with_env(pool.clone(), env).await;
    app.clock.set(NOW);
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let bob = bearer_for(&app, "sub-bob", "bob@example.com", "member").await;
    Users {
        app,
        pool,
        admin,
        ann,
        bob,
    }
}

async fn hear(u: &Users, mut event: Value, id: &str) {
    event["d"]["id"] = id.into();
    handle_event(&u.app.state, event.to_string())
        .await
        .expect("handled");
}

/// A Guild the bot has just joined; returns it as the Admin lists it.
async fn joined(u: &Users, discord_id: &str) -> Value {
    let event = include_str!("../discord/events/guild_create.json");
    let event = serde_json::from_str(event).expect("a captured event");
    hear(u, event, discord_id).await;
    let (_, guilds) = api(&u.app, "GET", "/discord/guilds", Some(&u.admin), None).await;
    let mut guilds = guilds.as_array().unwrap().iter();
    guilds
        .find(|g| g["discord_id"] == discord_id)
        .expect("listed")
        .clone()
}

async fn removed(u: &Users, discord_id: &str) {
    let event = include_str!("../discord/events/guild_delete.json");
    let event = serde_json::from_str(event).expect("a captured event");
    hear(u, event, discord_id).await;
}

async fn change(u: &Users, guild: &Value, change: Value) {
    let path = format!("/discord/guilds/{}", guild["id"].as_str().unwrap());
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(change)).await;
    assert_eq!(status, 200, "{body}");
}

/// A Guild with book club on, posting in `channel`.
async fn reading_guild(u: &Users, discord_id: &str, channel: &str) -> Value {
    let guild = joined(u, discord_id).await;
    let on = json!({ "book_club_enabled": true, "post_channel_id": channel });
    change(u, &guild, on).await;
    guild
}

fn messages_path(channel: &str) -> String {
    format!("/discord/api/v10/channels/{channel}/messages")
}

async fn answering(mock: &MockServer, channel: &str, answer: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(at(messages_path(channel)))
        .respond_with(answer)
        .mount(mock)
        .await;
}

fn taken() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({}))
}

/// The messages Discord got for `channel`, in order.
async fn posted(mock: &MockServer, channel: &str) -> Vec<Value> {
    let path = messages_path(channel);
    let requests = mock.received_requests().await.unwrap();
    let posts = requests.iter().filter(|r| r.url.path() == path);
    posts.map(|r| r.body_json().unwrap()).collect()
}

async fn contents(u: &Users, channel: &str) -> Vec<String> {
    let posts = posted(&u.app.mock, channel).await;
    let content = |p: &Value| p["content"].as_str().unwrap().to_owned();
    posts.iter().map(content).collect()
}

async fn post_claims(u: &Users) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM meeting_post_claims")
        .fetch_one(&u.pool)
        .await
        .unwrap()
}

/// A Meeting announced now, on Thursday 14 March at 19:00 Paris. The clock has
/// run on since [`NOW`]: what is planned before the switch was on is skipped.
async fn announced(u: &Users) -> Value {
    create(u, json!({ "starts_at": "2030-03-14T18:00:00Z" })).await
}

async fn run(u: &Users) {
    timer::run_due(&u.app.state).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_guild_with_book_club_on_is_told_once(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    let chess = joined(&u, CHESS_GUILD).await;
    change(&u, &chess, json!({ "post_channel_id": CHESS_CHANNEL })).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let dune = shared_edition(&u.pool, "9780441172719", "Dune").await;
    let series = create_series(&u, &u.admin, "Fondation").await;
    create(
        &u,
        json!({
            "starts_at": "2030-03-14T18:00:00Z",
            "place": "Chez Léa, @everyone",
            "link": "https://example.test/salon",
            "description": "On commence par le premier.\nVenez avec des questions.",
            "references": [
                reference("edition", &dune.to_string()),
                reference("series", &series),
            ],
        }),
    )
    .await;

    run(&u).await;
    run(&u).await;

    let posts = posted(&u.app.mock, BOOK_CHANNEL).await;
    assert_eq!(posts.len(), 1, "never twice: {posts:?}");
    assert_eq!(
        posts[0]["content"],
        "Nouvelle rencontre du club\n\
         Jeudi 14 mars à 19:00\n\
         Lieu\u{202f}: Chez Léa, @everyone\n\
         Lien\u{202f}: https://example.test/salon\n\
         Au programme\u{202f}: Dune · Fondation\n\
         \n\
         On commence par le premier.\n\
         Venez avec des questions.\n\
         \n\
         Dis dans l’appli si tu viens."
    );
    assert_eq!(posts[0]["allowed_mentions"], json!({ "parse": [] }));
    assert_eq!(posts[0]["enforce_nonce"], true);
    let nonce = posts[0]["nonce"].as_str().unwrap();
    assert!((1..=25).contains(&nonce.len()), "{nonce}");
    assert_eq!(posted(&u.app.mock, CHESS_CHANNEL).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_guild_gets_its_own_post_and_one_failing_does_not_stop_the_other(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    reading_guild(&u, CHESS_GUILD, CHESS_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, ResponseTemplate::new(500)).await;
    answering(&u.app.mock, CHESS_CHANNEL, taken()).await;
    announced(&u).await;

    run(&u).await;

    assert_eq!(contents(&u, CHESS_CHANNEL).await.len(), 1);
    assert_eq!(post_claims(&u).await, 1, "only what was taken");
    let nonce = |posts: Vec<Value>| posts[0]["nonce"].clone();
    assert_ne!(
        nonce(posted(&u.app.mock, BOOK_CHANNEL).await),
        nonce(posted(&u.app.mock, CHESS_CHANNEL).await)
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_processes_running_at_once_post_it_once(pool: PgPool) {
    let u = club(pool.clone()).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let other = TestApp::with_env(pool, &[BOT]).await;
    answering(&other.mock, BOOK_CHANNEL, taken()).await;
    announced(&u).await;
    u.app.clock.set(LATER);
    other.clock.set(LATER);

    tokio::join!(timer::run_due(&u.app.state), timer::run_due(&other.state));

    let sent = posted(&u.app.mock, BOOK_CHANNEL).await.len()
        + posted(&other.mock, BOOK_CHANNEL).await.len();
    assert_eq!(sent, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_late_post_goes_out_until_the_start(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    announced(&u).await;

    u.app.clock.set(datetime!(2030-03-14 17:59 UTC));
    run(&u).await;

    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_post_for_a_meeting_that_has_started_is_dropped(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    announced(&u).await;
    // Recorded after the fact.
    create(&u, json!({ "starts_at": "2030-02-01T18:00:00Z" })).await;

    u.app.clock.set(datetime!(2030-03-14 18:00 UTC));
    run(&u).await;

    assert_eq!(contents(&u, BOOK_CHANNEL).await, [] as [String; 0]);
    assert_eq!(post_claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancelled_meeting_is_no_longer_announced(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    let meeting = announced(&u).await;
    let cancel = format!("{}/cancel", path(&meeting));
    let (status, body) = api(&u.app, "POST", &cancel, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");

    run(&u).await;

    assert_eq!(contents(&u, BOOK_CHANNEL).await, [] as [String; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn turning_the_switch_on_replays_nothing(pool: PgPool) {
    let u = club(pool).await;
    let guild = joined(&u, BOOK_GUILD).await;
    change(&u, &guild, json!({ "post_channel_id": BOOK_CHANNEL })).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    announced(&u).await;

    u.app.clock.advance(time::Duration::minutes(1));
    change(&u, &guild, json!({ "book_club_enabled": true })).await;
    run(&u).await;

    assert_eq!(contents(&u, BOOK_CHANNEL).await, [] as [String; 0]);
    assert_eq!(post_claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_guild_that_cannot_be_posted_in_is_skipped_for_good(pool: PgPool) {
    let logs = crate::logs::capture();
    let u = club(pool).await;
    let no_channel = joined(&u, BOOK_GUILD).await;
    change(&u, &no_channel, json!({ "book_club_enabled": true })).await;
    let left = reading_guild(&u, CHESS_GUILD, CHESS_CHANNEL).await;
    // Held in memory when the removal comes.
    let held = guild_settings(&u.app.state, Id::new(CHESS_GUILD.parse().unwrap())).await;
    assert!(held.unwrap().is_some());
    removed(&u, CHESS_GUILD).await;
    let unusable = reading_guild(&u, "100000000000000005", BOOK_CHANNEL).await;
    let missing = json!({ "message": "Missing Permissions", "code": 50013 });
    let refusal = ResponseTemplate::new(403).set_body_json(missing);
    answering(&u.app.mock, BOOK_CHANNEL, refusal).await;
    create(
        &u,
        json!({ "starts_at": "2030-03-14T18:00:00Z", "place": "Chez Léa" }),
    )
    .await;

    run(&u).await;
    assert_eq!(post_claims(&u).await, 3);
    // Mended afterwards: too late.
    change(&u, &no_channel, json!({ "post_channel_id": CHESS_CHANNEL })).await;
    joined(&u, CHESS_GUILD).await;
    run(&u).await;

    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);
    assert_eq!(contents(&u, CHESS_CHANNEL).await, [] as [String; 0]);
    let logs = String::from_utf8(logs.lock().unwrap().clone()).unwrap();
    for guild in [&no_channel, &left, &unusable] {
        assert!(logs.contains(guild["id"].as_str().unwrap()), "{logs}");
    }
    for secret in ["Chez Léa", "Missing Permissions", "test-token"] {
        assert!(!logs.contains(secret), "{secret} in {logs}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_server_error_is_tried_again(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    announced(&u).await;

    let json = ResponseTemplate::new(500).set_body_json(json!({ "message": "oops", "code": 0 }));
    let html = ResponseTemplate::new(502).set_body_string("<html>Bad gateway</html>");
    for answer in [json, html] {
        u.app.mock.reset().await;
        answering(&u.app.mock, BOOK_CHANNEL, answer).await;
        run(&u).await;
        assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);
        assert_eq!(post_claims(&u).await, 0);
    }

    u.app.mock.reset().await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    run(&u).await;
    run(&u).await;
    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_discord_that_cannot_be_reached_is_tried_again(pool: PgPool) {
    let nowhere = ("DISCORD_API_BASE_URL", "http://127.0.0.1:1/discord");
    let u = club_with_env(pool.clone(), &[BOT, nowhere]).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    announced(&u).await;
    run(&u).await;
    assert_eq!(post_claims(&u).await, 0);

    let back = TestApp::with_env(pool, &[BOT]).await;
    back.clock.set(LATER);
    answering(&back.mock, BOOK_CHANNEL, taken()).await;
    timer::run_due(&back.state).await;
    assert_eq!(posted(&back.mock, BOOK_CHANNEL).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_bot_token_nothing_is_claimed(pool: PgPool) {
    let u = club_with_env(pool, &[]).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    announced(&u).await;

    run(&u).await;

    assert_eq!(post_claims(&u).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_post_needs_no_push_notifications(pool: PgPool) {
    let u = club_with_env(pool, &[BOT, ("EXPO_ACCESS_TOKEN", "")]).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    announced(&u).await;

    run(&u).await;

    assert_eq!(
        contents(&u, BOOK_CHANNEL).await,
        ["Nouvelle rencontre du club\n\
          Jeudi 14 mars à 19:00\n\
          \n\
          Dis dans l’appli si tu viens."]
    );
}

/// Discord takes 2000 characters; counted here as UTF-16, the stricter count.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_long_description_is_cut_to_fit(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let link = format!("https://example.test/{}", "a".repeat(100));
    create(
        &u,
        json!({
            "starts_at": "2030-03-14T18:00:00Z",
            "link": link,
            "description": "📚".repeat(2000),
        }),
    )
    .await;

    run(&u).await;

    let content = contents(&u, BOOK_CHANNEL).await.remove(0);
    assert!((1990..=2000).contains(&length(&content)), "{content}");
    assert!(content.contains(&link));
    assert!(
        content.ends_with("📚…\n\nDis dans l’appli si tu viens."),
        "{content}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_message_too_long_without_its_description_still_fits(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let mut books = Vec::new();
    for n in 0..10 {
        let title = format!("{n} {}", "é".repeat(490));
        let edition = shared_edition(&u.pool, &format!("978000000000{n}"), &title).await;
        books.push(reference("edition", &edition.to_string()));
    }
    let link = format!("https://example.test/{}", "a".repeat(1900));
    create(
        &u,
        json!({
            "starts_at": "2030-03-14T18:00:00Z",
            "place": "p".repeat(200),
            "link": link,
            "description": "d".repeat(2000),
            "references": books,
        }),
    )
    .await;

    run(&u).await;

    let content = contents(&u, BOOK_CHANNEL).await.remove(0);
    assert!(length(&content) <= 2000, "{}", length(&content));
    assert!(content.contains("Jeudi 14 mars à 19:00"));
    assert!(content.contains("9 é"), "every book is named: {content}");
    // A link is whole or absent.
    assert!(!content.contains("https://"), "{content}");
    assert!(content.contains("Lien\u{202f}: dans l’appli"), "{content}");
    assert!(content.ends_with("Dis dans l’appli si tu viens."));
}
