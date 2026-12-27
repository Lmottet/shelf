//! What Discord receives about a Meeting: tests set `Clock`, run what is due,
//! and read the requests the mock server got.

use serde_json::{Value, json};
use shelf_api::{
    discord::{guild_settings, handle_event},
    timer,
};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, macros::datetime};
use twilight_model::id::Id;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path as at},
};

use super::{
    create, edit, path,
    pushes::{NOW, cancel},
};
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

    let posts = posted_at(&u, datetime!(2030-03-14 17:59 UTC)).await;

    assert!(
        posts[0].starts_with("Nouvelle rencontre du club"),
        "{posts:?}"
    );
    assert!(posts[1].starts_with("Rappel de rencontre"), "{posts:?}");
    assert_eq!(posts.len(), 2);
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
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let meeting = announced(&u).await;
    cancel(&u, &meeting).await;

    run(&u).await;

    assert_eq!(
        contents(&u, BOOK_CHANNEL).await,
        ["Rencontre annulée\nJeudi 14 mars à 19:00"]
    );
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
    let unlogged = ["Chez Léa", "Missing Permissions", "test-token"];
    for (n, text) in unlogged.into_iter().enumerate() {
        assert!(!logs.contains(text), "entry {n} is in the logs");
    }
}

/// As during a deploy: one process serves the change, another posts.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_channel_chosen_through_another_process_is_used_at_once(pool: PgPool) {
    let u = club(pool.clone()).await;
    let guild = joined(&u, BOOK_GUILD).await;
    change(&u, &guild, json!({ "book_club_enabled": true })).await;
    let other = TestApp::with_env(pool, &[BOT]).await;
    other.clock.set(NOW);
    answering(&other.mock, BOOK_CHANNEL, taken()).await;
    let held = guild_settings(&other.state, Id::new(BOOK_GUILD.parse().unwrap())).await;
    assert_eq!(held.unwrap().expect("joined").post_channel_id, None);
    change(&u, &guild, json!({ "post_channel_id": BOOK_CHANNEL })).await;
    announced(&u).await;
    // Past the announcement, well before what is held is read again for its age.
    other.clock.set(NOW + Duration::minutes(1));

    timer::run_due(&other.state).await;

    assert_eq!(posted(&other.mock, BOOK_CHANNEL).await.len(), 1);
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
        // The tries of one run.
        assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 3);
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

/// What a run at `at` adds to the book Guild's channel.
async fn posted_at(u: &Users, at: OffsetDateTime) -> Vec<String> {
    u.app.clock.set(at);
    let before = contents(u, BOOK_CHANNEL).await.len();
    run(u).await;
    contents(u, BOOK_CHANNEL).await.split_off(before)
}

/// A book Guild that takes every post, and a Meeting on 14 March already
/// announced in it.
async fn told(u: &Users) -> Value {
    reading_guild(u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let meeting = create(
        u,
        json!({ "starts_at": "2030-03-14T18:00:00Z", "place": "Chez Léa" }),
    )
    .await;
    assert_eq!(posted_at(u, NOW + Duration::minutes(1)).await.len(), 1);
    meeting
}

const NOTHING: [String; 0] = [];

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn quick_edits_make_one_changed_post_with_the_final_values(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;

    u.app.clock.set(datetime!(2030-03-02 10:00 UTC));
    edit(&u, &meeting, json!({ "starts_at": "2030-03-15T18:00:00Z" })).await;
    u.app.clock.set(datetime!(2030-03-02 10:04 UTC));
    let link = "https://example.test/salon";
    let body = json!({ "place": "Au café", "link": link });
    edit(&u, &meeting, body).await;
    let changed_at: OffsetDateTime = sqlx::query_scalar("SELECT changed_at FROM meetings")
        .fetch_one(&u.pool)
        .await
        .unwrap();

    u.app.clock.set(datetime!(2030-03-02 10:08 UTC));
    let due = timer::run_due(&u.app.state).await.expect("to come");
    // Five minutes after the last edit.
    let quiet = changed_at + Duration::minutes(5);
    assert_eq!(due, quiet);
    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);

    assert_eq!(
        posted_at(&u, quiet).await,
        ["Rencontre modifiée\n\
          Vendredi 15 mars à 19:00\n\
          Lieu\u{202f}: Au café\n\
          Lien\u{202f}: https://example.test/salon\n\
          \n\
          Dis dans l’appli si tu viens."]
    );
    assert_eq!(
        posted_at(&u, datetime!(2030-03-02 11:00 UTC)).await,
        NOTHING
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn other_edits_post_nothing_and_a_later_change_posts_again(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;

    u.app.clock.set(datetime!(2030-03-02 10:00 UTC));
    let body = json!({ "description": "Autre chose", "ends_at": "2030-03-14T20:00:00Z" });
    edit(&u, &meeting, body).await;
    assert_eq!(
        posted_at(&u, datetime!(2030-03-02 11:00 UTC)).await,
        NOTHING
    );

    edit(&u, &meeting, json!({ "place": "Au café" })).await;
    let first = posted_at(&u, datetime!(2030-03-02 12:00 UTC)).await;
    assert_eq!(first.len(), 1);
    // What was cleared is said, or the post would look like the last one.
    edit(&u, &meeting, json!({ "place": null })).await;
    assert_eq!(
        posted_at(&u, datetime!(2030-03-02 13:00 UTC)).await,
        ["Rencontre modifiée\n\
          Jeudi 14 mars à 19:00\n\
          Lieu retiré\n\
          \n\
          Autre chose\n\
          \n\
          Dis dans l’appli si tu viens."]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_late_changed_post_goes_out_until_the_start(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    edit(&u, &meeting, json!({ "place": "Au café" })).await;

    let posts = posted_at(&u, datetime!(2030-03-14 17:59 UTC)).await;

    let changed = |p: &String| p.starts_with("Rencontre modifiée");
    assert_eq!(posts.iter().filter(|p| changed(p)).count(), 1, "{posts:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_change_not_yet_quiet_at_the_start_is_never_posted(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    posted_at(&u, datetime!(2030-03-14 17:00 UTC)).await;
    u.app.clock.set(datetime!(2030-03-14 17:57 UTC));
    edit(&u, &meeting, json!({ "place": "Au café" })).await;

    assert_eq!(
        posted_at(&u, datetime!(2030-03-14 18:03 UTC)).await,
        NOTHING
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_change_made_before_the_switch_was_on_is_not_posted(pool: PgPool) {
    let u = club(pool).await;
    let guild = joined(&u, BOOK_GUILD).await;
    change(&u, &guild, json!({ "post_channel_id": BOOK_CHANNEL })).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let meeting = announced(&u).await;
    u.app.clock.set(datetime!(2030-03-02 10:00 UTC));
    edit(&u, &meeting, json!({ "place": "Au café" })).await;

    u.app.clock.set(datetime!(2030-03-02 10:02 UTC));
    change(&u, &guild, json!({ "book_club_enabled": true })).await;

    assert_eq!(
        posted_at(&u, datetime!(2030-03-02 11:00 UTC)).await,
        NOTHING
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancellation_is_posted_once_and_stops_the_rest(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(datetime!(2030-03-02 10:00 UTC));
    let body = json!({ "link": "https://example.test/salon", "description": "Venez" });
    edit(&u, &meeting, body).await;
    cancel(&u, &meeting).await;

    // Nothing is said of a link to a Meeting that will not be, and nobody is
    // asked to answer.
    assert_eq!(
        posted_at(&u, datetime!(2030-03-02 11:00 UTC)).await,
        ["Rencontre annulée\nJeudi 14 mars à 19:00\nLieu\u{202f}: Chez Léa"]
    );
    // The evening before.
    assert_eq!(posted_at(&u, REMINDER).await, NOTHING);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_meeting_posts_nothing(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(datetime!(2030-03-02 10:00 UTC));
    edit(&u, &meeting, json!({ "place": "Au café" })).await;
    let (status, _) = api(&u.app, "DELETE", &path(&meeting), Some(&u.admin), None).await;
    assert_eq!(status, 204);

    assert_eq!(posted_at(&u, REMINDER).await, NOTHING);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_late_cancellation_goes_out_until_the_start(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    cancel(&u, &meeting).await;

    let posts = posted_at(&u, datetime!(2030-03-14 17:59 UTC)).await;

    assert_eq!(posts.len(), 1);
    assert!(posts[0].starts_with("Rencontre annulée"), "{posts:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cancellation_of_a_meeting_that_has_started_is_dropped(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    cancel(&u, &meeting).await;

    assert_eq!(
        posted_at(&u, datetime!(2030-03-14 18:00 UTC)).await,
        NOTHING
    );
}

/// 20:00 in Paris the day before the Meeting [`told`] creates.
const REMINDER: OffsetDateTime = datetime!(2030-03-13 19:00 UTC);

async fn answer(u: &Users, token: &str, meeting: &Value) {
    let url = format!("{}/answer", path(meeting));
    let body = json!({ "going": true });
    let (status, body) = api(&u.app, "PUT", &url, Some(token), Some(body)).await;
    assert_eq!(status, 200, "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_reminder_says_how_many_are_going_and_names_nobody(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    answer(&u, &u.ann, &meeting).await;
    answer(&u, &u.bob, &meeting).await;

    u.app.clock.set(REMINDER - Duration::hours(1));
    assert_eq!(timer::run_due(&u.app.state).await, Some(REMINDER));
    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 1);

    assert_eq!(
        posted_at(&u, REMINDER).await,
        ["Rappel de rencontre\n\
          Jeudi 14 mars à 19:00\n\
          Lieu\u{202f}: Chez Léa\n\
          2 personnes viennent.\n\
          \n\
          Dis dans l’appli si tu viens."]
    );
    assert_eq!(posted_at(&u, REMINDER + Duration::hours(1)).await, NOTHING);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_reminder_counts_one_or_nobody(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    let second = create(&u, json!({ "starts_at": "2030-03-21T18:00:00Z" })).await;
    posted_at(&u, NOW + Duration::minutes(2)).await;
    answer(&u, &u.ann, &meeting).await;

    let one = posted_at(&u, REMINDER).await;
    let nobody = posted_at(&u, REMINDER + Duration::days(7)).await;

    assert_eq!(second["going"], json!([]));
    assert!(one[0].contains("\n1 personne vient.\n"), "{one:?}");
    assert!(
        nobody[0].contains("\nPersonne n’a encore dit venir.\n"),
        "{nobody:?}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_reminder_follows_a_reschedule(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    assert_eq!(posted_at(&u, REMINDER).await.len(), 1);
    edit(&u, &meeting, json!({ "starts_at": "2030-03-14T19:00:00Z" })).await;
    // The same evening: the change is told, the Reminder has been.
    let same_day = posted_at(&u, REMINDER + Duration::minutes(10)).await;
    assert_eq!(same_day.len(), 1, "{same_day:?}");

    edit(&u, &meeting, json!({ "starts_at": "2030-03-20T18:00:00Z" })).await;
    assert_eq!(posted_at(&u, REMINDER + Duration::days(1)).await.len(), 1);
    let again = posted_at(&u, datetime!(2030-03-19 19:00 UTC)).await;

    assert_eq!(again.len(), 1, "{again:?}");
    assert!(
        again[0].starts_with("Rappel de rencontre\nMercredi 20 mars à 19:00"),
        "{again:?}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_start_set_after_its_evening_before_has_no_reminder(pool: PgPool) {
    let u = club(pool).await;
    reading_guild(&u, BOOK_GUILD, BOOK_CHANNEL).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    u.app.clock.set(REMINDER + Duration::minutes(30));
    create(&u, json!({ "starts_at": "2030-03-14T18:00:00Z" })).await;

    let posts = posted_at(&u, REMINDER + Duration::hours(1)).await;

    assert_eq!(posts.len(), 1, "{posts:?}");
    assert!(
        posts[0].starts_with("Nouvelle rencontre du club"),
        "{posts:?}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reminder_planned_before_the_switch_was_on_is_not_posted(pool: PgPool) {
    let u = club(pool).await;
    let guild = joined(&u, BOOK_GUILD).await;
    change(&u, &guild, json!({ "post_channel_id": BOOK_CHANNEL })).await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    announced(&u).await;
    u.app.clock.set(REMINDER + Duration::minutes(1));
    change(&u, &guild, json!({ "book_club_enabled": true })).await;

    assert_eq!(posted_at(&u, REMINDER + Duration::hours(1)).await, NOTHING);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_late_reminder_goes_out_until_the_start(pool: PgPool) {
    let u = club(pool).await;
    told(&u).await;

    let posts = posted_at(&u, datetime!(2030-03-14 17:59 UTC)).await;

    assert_eq!(posts.len(), 1);
    assert!(posts[0].starts_with("Rappel de rencontre"), "{posts:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reminder_for_a_meeting_that_has_started_is_dropped(pool: PgPool) {
    let u = club(pool).await;
    told(&u).await;

    assert_eq!(
        posted_at(&u, datetime!(2030-03-14 18:00 UTC)).await,
        NOTHING
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_released_post_is_retried_within_minutes(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(datetime!(2030-03-14 17:15 UTC));
    cancel(&u, &meeting).await;
    u.app.mock.reset().await;
    answering(&u.app.mock, BOOK_CHANNEL, ResponseTemplate::new(503)).await;

    let retry = timer::run_due(&u.app.state).await.expect("to try again");

    let wait = retry - u.app.state.clock.now();
    assert!(
        wait > Duration::ZERO && wait <= Duration::minutes(5),
        "{wait}"
    );
    u.app.mock.reset().await;
    answering(&u.app.mock, BOOK_CHANNEL, taken()).await;
    let posts = posted_at(&u, retry).await;
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert!(posts[0].starts_with("Rencontre annulée"), "{posts:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_released_post_is_not_retried_past_the_start(pool: PgPool) {
    let u = club(pool).await;
    let meeting = told(&u).await;
    u.app.clock.set(datetime!(2030-03-14 17:59 UTC));
    cancel(&u, &meeting).await;
    u.app.mock.reset().await;
    answering(&u.app.mock, BOOK_CHANNEL, ResponseTemplate::new(503)).await;

    assert_eq!(timer::run_due(&u.app.state).await, None);
    // The tries of one run, with one nonce, and no run to come.
    assert_eq!(contents(&u, BOOK_CHANNEL).await.len(), 3);
}
