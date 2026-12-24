//! The bot seen from outside: one gateway event in, the Guild list out.
//!
//! The events are not captures: they were written on 2026-12-23 from Discord's
//! documented shapes and twilight 0.18's models, with invented names and ids.

use time::Duration;
use twilight_gateway::{Intents, Shard, ShardId};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{header, method, path},
};

use serde_json::{Value, json};
use shelf_api::{discord::handle_event, router::build_router, state::AppState};
use sqlx::PgPool;

use crate::support::{
    TestApp, Users, api, get, json_body, unreachable_state, unreachable_state_with, users,
};

const BOOK_GUILD: &str = "100000000000000001";

fn dispatch(kind: &str, data: &Value) -> String {
    json!({ "op": 0, "s": 1, "t": kind, "d": data }).to_string()
}

fn guild_create(id: &str, name: &str) -> String {
    dispatch(
        "GUILD_CREATE",
        &json!({
            "id": id, "name": name, "icon": null, "splash": null, "discovery_splash": null,
            "banner": null, "description": null, "vanity_url_code": null,
            "application_id": null, "afk_channel_id": null, "afk_timeout": 300,
            "system_channel_id": null, "system_channel_flags": 0, "rules_channel_id": null,
            "public_updates_channel_id": null, "safety_alerts_channel_id": null,
            "owner_id": "200000000000000002", "verification_level": 0,
            "default_message_notifications": 0, "explicit_content_filter": 0,
            "mfa_level": 0, "nsfw_level": 0, "premium_tier": 0,
            "premium_progress_bar_enabled": false, "preferred_locale": "en-US",
            "features": [], "roles": [], "emojis": [], "stickers": [],
            "channels": [], "threads": [], "members": [], "presences": [],
            "voice_states": [], "stage_instances": [], "guild_scheduled_events": [],
            "joined_at": "2026-01-02T03:04:05.000000+00:00", "large": false,
            "member_count": 3, "unavailable": false
        }),
    )
}

async fn hear(u: &Users, event: String) {
    handle_event(&u.app.state, event).await.expect("handled");
}

async fn guilds(u: &Users) -> Vec<Value> {
    let (status, body) = api(&u.app, "GET", "/discord/guilds", Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().unwrap().clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_joined_guild_is_listed_with_only_fun_slash_commands_on(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;

    let listed = guilds(&u).await;
    assert_eq!(listed.len(), 1);
    let guild = &listed[0];
    assert_eq!(guild["discord_id"], BOOK_GUILD);
    assert_eq!(guild["name"], "Book Club");
    assert_eq!(guild["commands_enabled"], true);
    assert_eq!(guild["reactions_enabled"], false);
    assert_eq!(guild["birthdays_enabled"], false);
    assert_eq!(guild["songs_enabled"], false);
    assert_eq!(guild["post_channel_id"], Value::Null);
    assert_eq!(guild["left_at"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_lists_guilds(pool: PgPool) {
    let u = users(pool).await;
    for (bearer, want) in [(None, 401), (Some(&u.ann), 403)] {
        let (status, _) = api(
            &u.app,
            "GET",
            "/discord/guilds",
            bearer.map(String::as_str),
            None,
        )
        .await;
        assert_eq!(status, want);
    }
}

const CHESS_GUILD: &str = "100000000000000003";

fn guild_update(id: &str, name: &str) -> String {
    let mut event: Value = serde_json::from_str(&guild_create(id, name)).unwrap();
    event["t"] = "GUILD_UPDATE".into();
    event.to_string()
}

fn guild_delete(id: &str) -> String {
    dispatch("GUILD_DELETE", &json!({ "id": id }))
}

fn outage(id: &str) -> String {
    dispatch("GUILD_DELETE", &json!({ "id": id, "unavailable": true }))
}

fn unavailable_guild_create(id: &str) -> String {
    dispatch("GUILD_CREATE", &json!({ "id": id, "unavailable": true }))
}

/// READY, listing every Guild the bot is in, each still unavailable.
fn ready(ids: &[&str]) -> String {
    let guilds: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "id": id, "unavailable": true }))
        .collect();
    dispatch(
        "READY",
        &json!({
            "v": 10,
            "user": {
                "id": "300000000000000004", "username": "shelf-test", "discriminator": "0000",
                "avatar": null, "bot": true, "mfa_enabled": true
            },
            "application": { "id": "300000000000000004", "flags": 0 },
            "guilds": guilds,
            "session_id": "test-session",
            "resume_gateway_url": "wss://gateway.example"
        }),
    )
}

/// What an Admin chose for every Guild, as the settings page will write it.
async fn choose_settings(u: &Users) {
    sqlx::query(
        "UPDATE guilds SET commands_enabled = false, songs_enabled = true, post_channel_id = 42",
    )
    .execute(&u.pool)
    .await
    .unwrap();
}

fn assert_chosen_settings(guild: &Value) {
    assert_eq!(guild["commands_enabled"], false);
    assert_eq!(guild["songs_enabled"], true);
    assert_eq!(guild["post_channel_id"], "42");
}

async fn updated_at(u: &Users) -> time::OffsetDateTime {
    sqlx::query_scalar("SELECT updated_at FROM guilds")
        .fetch_one(&u.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_repeated_join_changes_nothing_but_the_name(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    choose_settings(&u).await;
    let id = guilds(&u).await[0]["id"].clone();
    let first = updated_at(&u).await;

    u.app.clock.advance(Duration::minutes(1));
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    assert_eq!(updated_at(&u).await, first);

    hear(&u, guild_create(BOOK_GUILD, "Paper Club")).await;
    let listed = guilds(&u).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["id"], id);
    assert_eq!(listed[0]["name"], "Paper Club");
    assert_chosen_settings(&listed[0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_renamed_guild_shows_its_new_name(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    hear(&u, guild_update(BOOK_GUILD, "Paper Club")).await;
    assert_eq!(guilds(&u).await[0]["name"], "Paper Club");

    // A Guild never recorded is not recorded by a rename.
    hear(&u, guild_update(CHESS_GUILD, "Chess")).await;
    assert_eq!(guilds(&u).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_removed_guild_is_left_and_keeps_its_settings_for_a_new_invite(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Atlas")).await;
    choose_settings(&u).await;
    hear(&u, guild_create(CHESS_GUILD, "Chess")).await;

    hear(&u, guild_delete(BOOK_GUILD)).await;
    let listed = guilds(&u).await;
    // Left Guilds come last, whatever their name.
    assert_eq!(listed[0]["name"], "Chess");
    assert_eq!(listed[1]["name"], "Atlas");
    assert!(listed[1]["left_at"].is_string(), "{}", listed[1]);
    assert_chosen_settings(&listed[1]);

    hear(&u, guild_create(BOOK_GUILD, "Atlas")).await;
    let listed = guilds(&u).await;
    assert_eq!(listed[0]["name"], "Atlas");
    assert_eq!(listed[0]["left_at"], Value::Null);
    assert_chosen_settings(&listed[0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_outage_is_not_a_removal(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    hear(&u, outage(BOOK_GUILD)).await;
    hear(&u, unavailable_guild_create(BOOK_GUILD)).await;
    // An unavailable Guild has no name to record it under.
    hear(&u, unavailable_guild_create(CHESS_GUILD)).await;

    let listed = guilds(&u).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["name"], "Book Club");
    assert_eq!(listed[0]["left_at"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_guild_removed_while_the_bot_was_offline_is_left_on_ready(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Atlas")).await;
    hear(&u, guild_create(CHESS_GUILD, "Chess")).await;

    // Chess is listed though unavailable; Atlas is gone.
    hear(&u, ready(&[CHESS_GUILD])).await;

    let listed = guilds(&u).await;
    assert_eq!(listed[0]["name"], "Chess");
    assert_eq!(listed[0]["left_at"], Value::Null);
    assert_eq!(listed[1]["name"], "Atlas");
    assert!(listed[1]["left_at"].is_string(), "{}", listed[1]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unreadable_event_is_refused_without_quoting_it(pool: PgPool) {
    let u = users(pool).await;
    let event = dispatch("GUILD_CREATE", &json!({ "name": "Secret Name" }));
    let error = handle_event(&u.app.state, event).await.unwrap_err();
    assert!(!format!("{error} {error:?}").contains("Secret Name"));
    assert_eq!(guilds(&u).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_event_the_bot_has_no_use_for_is_ignored(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, dispatch("TYPING_START", &json!({}))).await;
    hear(&u, json!({ "op": 11 }).to_string()).await;
    assert_eq!(guilds(&u).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_token_there_is_no_discord_client_and_no_bot(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert!(app.state.discord.http().is_none());
    assert!(shelf_api::discord::start(app.state).is_none());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_discord_client_presents_the_token_to_the_overridden_base_url(pool: PgPool) {
    let app = TestApp::with_env(pool, &[("DISCORD_BOT_TOKEN", "test-token")]).await;
    Mock::given(method("GET"))
        .and(path("/discord/api/v10/users/@me"))
        .and(header("authorization", "Bot test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "300000000000000004", "username": "shelf-test", "discriminator": "0000",
            "avatar": null
        })))
        .expect(1)
        .mount(&app.mock)
        .await;

    let http = app.state.discord.http().expect("a token is set");
    http.current_user().await.expect("answered");
    assert!(!format!("{:?}", app.state).contains("test-token"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bot_is_down_until_discord_greets_it(pool: PgPool) {
    let u = users(pool).await;
    let status = &u.app.state.discord;
    u.app.clock.advance(Duration::minutes(7));
    assert!(status.down_for().expect("not connected") >= Duration::minutes(7));

    hear(&u, ready(&[])).await;
    assert_eq!(status.down_for(), None);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_resumed_session_counts_as_connected(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, dispatch("RESUMED", &json!({}))).await;
    assert_eq!(u.app.state.discord.down_for(), None);
}

/// `GET /healthz/bot` as an external monitor asks it: not signed in, and with
/// no database behind the app.
async fn bot_health(state: &AppState) -> (u16, Value) {
    let res = get(build_router(state.clone()), "/healthz/bot").await;
    let status = res.status().as_u16();
    (status, json_body(res).await)
}

/// A bot that should be connected, on an app whose Postgres is unreachable.
fn state_with_a_bot() -> AppState {
    unreachable_state_with(&[("DISCORD_BOT_TOKEN", "test-token")])
}

/// What the gateway tells the app when its connection drops.
fn drop_connection(state: &AppState) {
    state.discord.set_connected(false);
}

#[tokio::test]
async fn without_a_token_the_bot_is_never_reported_down() {
    let state = unreachable_state();
    state.clock.advance(Duration::hours(1));
    assert_eq!(bot_health(&state).await, (200, json!({ "status": "ok" })));
}

#[tokio::test]
async fn a_bot_that_never_connects_is_reported_down_after_five_minutes() {
    let state = state_with_a_bot();
    state.clock.advance(Duration::minutes(4));
    assert_eq!(bot_health(&state).await.0, 200);

    state.clock.advance(Duration::minutes(2));
    let (status, body) = bot_health(&state).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(body["code"], "bot_disconnected");
}

#[tokio::test]
async fn a_dropped_bot_is_reported_down_five_minutes_after_the_drop() {
    let state = state_with_a_bot();
    handle_event(&state, dispatch("RESUMED", &json!({})))
        .await
        .unwrap();
    state.clock.advance(Duration::hours(3));
    assert_eq!(bot_health(&state).await.0, 200);

    drop_connection(&state);
    state.clock.advance(Duration::minutes(4));
    // Every failed reconnect says so again: the five minutes do not restart.
    drop_connection(&state);
    assert_eq!(bot_health(&state).await.0, 200);
    state.clock.advance(Duration::minutes(2));
    assert_eq!(bot_health(&state).await.0, 503);

    handle_event(&state, dispatch("RESUMED", &json!({})))
        .await
        .unwrap();
    assert_eq!(bot_health(&state).await.0, 200);
}

/// The live connection is not tested, but building its TLS connector panics
/// when the dependencies leave rustls without exactly one crypto provider.
#[tokio::test]
async fn the_gateway_connector_can_be_built() {
    let _shard = Shard::new(ShardId::ONE, "test-token".into(), Intents::GUILDS);
}
