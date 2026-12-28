//! The bot seen from outside: one gateway event in, the Guild list out.
//!
//! The events in `events/` were captured on 2026-12-24 from the development
//! application in a private test Guild. Ids, names, tokens and times are
//! invented, and the channel and role lists are cut to one of each kind. Only
//! what cannot be made to happen, an outage, is written by hand.

mod birthdays;
mod command_replies;
mod commands;
mod library_commands;
mod links;
mod random_replies;
mod random_songs;
mod reactions;
mod silence;
mod songs;
mod triggers;

use futures_util::FutureExt;
use time::{Duration, OffsetDateTime};
use twilight_gateway::{Intents, Shard, ShardId};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{header, method, path},
};

use serde_json::{Value, json};
use shelf_api::{
    discord::{GuildSettings, Intake, guild_settings, handle_event},
    router::build_router,
    state::AppState,
    timer,
};
use sqlx::PgPool;
use twilight_model::id::Id;

use crate::support::{
    TestApp, Users, api, get, json_body, unreachable_state, unreachable_state_with, users,
    users_with_env,
};

const BOOK_GUILD: &str = "100000000000000001";

fn dispatch(kind: &str, data: &Value) -> String {
    json!({ "op": 0, "s": 1, "t": kind, "d": data }).to_string()
}

/// A captured event, for a test to change what it is about.
fn captured(json: &str) -> Value {
    serde_json::from_str(json).expect("a captured event")
}

fn guild_create(id: &str, name: &str) -> String {
    let mut event = captured(include_str!("events/guild_create.json"));
    event["d"]["id"] = id.into();
    event["d"]["name"] = name.into();
    event.to_string()
}

fn resumed() -> String {
    include_str!("events/resumed.json").to_owned()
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
    assert_eq!(guild["book_club_enabled"], false);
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
    let mut event = captured(include_str!("events/guild_update.json"));
    event["d"]["id"] = id.into();
    event["d"]["name"] = name.into();
    event.to_string()
}

fn guild_delete(id: &str) -> String {
    let mut event = captured(include_str!("events/guild_delete.json"));
    event["d"]["id"] = id.into();
    event.to_string()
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
    let mut event = captured(include_str!("events/ready.json"));
    event["d"]["guilds"] = guilds.into();
    event.to_string()
}

/// Settings an Admin chose for every Guild.
async fn choose_settings(u: &Users) {
    for guild in guilds(u).await {
        let change = json!({
            "commands_enabled": false, "songs_enabled": true, "post_channel_id": "42"
        });
        let (status, body) = change_guild(u, &guild, change).await;
        assert_eq!(status, 200, "{body}");
    }
}

fn guild_path(guild: &Value) -> String {
    format!("/discord/guilds/{}", guild["id"].as_str().unwrap())
}

async fn change_guild(u: &Users, guild: &Value, change: Value) -> (u16, Value) {
    let path = guild_path(guild);
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(change)).await;
    (status, body)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_changes_one_setting_at_a_time(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    let mut expected = guild.clone();

    for (field, value) in [
        ("commands_enabled", json!(false)),
        ("reactions_enabled", json!(true)),
        ("birthdays_enabled", json!(true)),
        ("songs_enabled", json!(true)),
        ("book_club_enabled", json!(true)),
        ("book_club_enabled", json!(false)),
        ("post_channel_id", json!("400000000000000005")),
        ("post_channel_id", Value::Null),
    ] {
        let mut change = json!({});
        change[field] = value.clone();
        let (status, body) = change_guild(&u, &guild, change).await;
        expected[field] = value;
        // Turning random Songs on picks when the first is due.
        if field == "songs_enabled" {
            assert!(body["next_song_at"].is_string(), "{body}");
            expected["next_song_at"] = body["next_song_at"].clone();
        }
        assert_eq!((status, &body), (200, &expected));
        assert_eq!(guilds(&u).await[0], expected);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_change_that_cannot_be_read_saves_nothing(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();

    for change in [
        json!({ "songs_enabled": null }),
        json!({ "book_club_enabled": null }),
        json!({ "post_channel_id": "general" }),
        json!({ "post_channel_id": "0" }),
        json!({ "post_channel_id": "18446744073709551615" }),
        json!({ "post_channel_id": 42 }),
        json!({ "name": "Renamed" }),
    ] {
        let (status, body) = change_guild(&u, &guild, change.clone()).await;
        assert_eq!(status, 422, "{change}: {body}");
    }
    assert_eq!(guilds(&u).await[0], guild);

    let unknown = json!({ "id": "01936f7e-0000-7000-8000-000000000999" });
    let (status, _) = change_guild(&u, &unknown, json!({ "songs_enabled": true })).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_changes_a_guild(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    for (bearer, want) in [(None, 401), (Some(u.ann.as_str()), 403)] {
        let change = json!({ "songs_enabled": true });
        let (status, _) = api(&u.app, "PATCH", &guild_path(&guild), bearer, Some(change)).await;
        assert_eq!(status, want);
    }
    assert_eq!(guilds(&u).await[0], guild);
}

fn assert_chosen_settings(guild: &Value) {
    assert_eq!(guild["commands_enabled"], false);
    assert_eq!(guild["songs_enabled"], true);
    assert_eq!(guild["post_channel_id"], "42");
}

/// When book club was last turned on.
async fn book_club_since(u: &Users) -> Option<time::OffsetDateTime> {
    sqlx::query_scalar("SELECT book_club_enabled_at FROM guilds")
        .fetch_one(&u.pool)
        .await
        .unwrap()
}

/// Whether a write left the timer a wake; takes it.
fn woken(u: &Users) -> bool {
    u.app.state.timer_wake.notified().now_or_never().is_some()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn book_club_remembers_when_it_was_last_turned_on(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    assert_eq!(book_club_since(&u).await, None);
    let change = |on: bool| json!({ "book_club_enabled": on });

    change_guild(&u, &guild, change(true)).await;
    let first = book_club_since(&u).await.expect("turned on");
    assert!(woken(&u), "turned on");

    u.app.clock.advance(Duration::minutes(1));
    change_guild(&u, &guild, change(true)).await;
    change_guild(&u, &guild, json!({ "songs_enabled": true })).await;
    assert_eq!(book_club_since(&u).await, Some(first), "already on");

    change_guild(&u, &guild, change(false)).await;
    assert_eq!(book_club_since(&u).await, Some(first), "turned off");

    u.app.clock.advance(Duration::minutes(1));
    change_guild(&u, &guild, change(true)).await;
    let again = book_club_since(&u).await.expect("turned on");
    assert!(
        again - first >= Duration::minutes(2),
        "{first} then {again}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn book_club_registers_no_slash_command(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    let (status, body) = change_guild(&u, &guild, json!({ "book_club_enabled": true })).await;
    assert_eq!(status, 200, "{body}");
    assert!(u.app.mock.received_requests().await.unwrap().is_empty());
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
    hear(&u, resumed()).await;
    assert_eq!(u.app.state.discord.down_for(), None);
}

async fn delete_guild(u: &Users, guild: &Value, bearer: Option<&str>) -> (u16, Value) {
    let (status, body) = api(&u.app, "DELETE", &guild_path(guild), bearer, None).await;
    (status, body)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_left_guild_is_deleted_for_good(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    hear(&u, guild_delete(BOOK_GUILD)).await;

    let (status, body) = delete_guild(&u, &guild, Some(&u.admin)).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(guilds(&u).await, [] as [Value; 0]);
    let (status, _) = delete_guild(&u, &guild, Some(&u.admin)).await;
    assert_eq!(status, 404);

    // A new invite starts over.
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    assert_eq!(guilds(&u).await[0]["left_at"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_guild_the_bot_is_still_in_cannot_be_deleted(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();

    let (status, body) = delete_guild(&u, &guild, Some(&u.admin)).await;
    assert_eq!((status, &body["code"]), (409, &json!("guild_joined")));
    assert_eq!(guilds(&u).await[0], guild);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_deletes_a_guild(pool: PgPool) {
    let u = users(pool).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    hear(&u, guild_delete(BOOK_GUILD)).await;
    for (bearer, want) in [(None, 401), (Some(u.ann.as_str()), 403)] {
        let (status, _) = delete_guild(&u, &guild, bearer).await;
        assert_eq!(status, want);
    }
    assert_eq!(guilds(&u).await.len(), 1);
}

/// The settings the bot itself reads.
async fn settings(u: &Users, discord_id: &str) -> Option<GuildSettings> {
    let id = Id::new(discord_id.parse().unwrap());
    guild_settings(&u.app.state, id).await.expect("read")
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bot_reads_settings_from_memory_and_reloads_them(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(settings(&u, BOOK_GUILD).await, None);
    // A join is seen at once, although the settings were just read.
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    assert_eq!(
        settings(&u, BOOK_GUILD).await,
        Some(GuildSettings {
            commands_enabled: true,
            reactions_enabled: false,
            birthdays_enabled: false,
            songs_enabled: false,
            book_club_enabled: false,
            post_channel_id: None,
            silenced_until: None,
            next_song_at: None,
        })
    );

    // So is an Admin's edit.
    choose_settings(&u).await;
    let chosen = settings(&u, BOOK_GUILD).await.expect("known");
    assert!(chosen.songs_enabled && !chosen.commands_enabled);
    assert_eq!(chosen.post_channel_id, Some(Id::new(42)));
    let book_guild = guilds(&u).await[0].clone();
    let (status, _) = change_guild(&u, &book_guild, json!({ "book_club_enabled": true })).await;
    assert_eq!(status, 200);
    assert!(settings(&u, BOOK_GUILD).await.unwrap().book_club_enabled);

    // A change the API did not make is seen after 5 minutes.
    sqlx::query("UPDATE guilds SET reactions_enabled = true")
        .execute(&u.pool)
        .await
        .unwrap();
    u.app.clock.advance(Duration::minutes(4));
    assert!(!settings(&u, BOOK_GUILD).await.unwrap().reactions_enabled);
    u.app.clock.advance(Duration::minutes(1));
    assert!(settings(&u, BOOK_GUILD).await.unwrap().reactions_enabled);

    // And a deletion at once.
    let guild = guilds(&u).await[0].clone();
    hear(&u, guild_delete(BOOK_GUILD)).await;
    let (status, _) = delete_guild(&u, &guild, Some(&u.admin)).await;
    assert_eq!(status, 204);
    assert_eq!(settings(&u, BOOK_GUILD).await, None);
}

const BOT: &str = "300000000000000004";
const BOT_ROLE: &str = "500000000000000001";
const TOKEN: (&str, &str) = ("DISCORD_BOT_TOKEN", "test-token");
const VIEW: u64 = 1 << 10;
const SEND: u64 = 1 << 11;

fn role(id: &str, permissions: u64) -> Value {
    json!({
        "id": id, "name": "role", "color": 0,
        "colors": { "primary_color": 0, "secondary_color": null, "tertiary_color": null },
        "hoist": false, "managed": false, "mentionable": false,
        "permissions": permissions.to_string(), "position": 0, "flags": 0
    })
}

/// A permission overwrite, for a role (`0`) or a member (`1`).
fn overwrite(id: &str, kind: u8, allow: u64, deny: u64) -> Value {
    json!({ "id": id, "type": kind, "allow": allow.to_string(), "deny": deny.to_string() })
}

/// A channel of the book Guild; `kind` 0 is text, 2 voice, 5 announcements.
fn channel(id: u64, kind: u8, name: &str, position: i32, overwrites: &[Value]) -> Value {
    json!({
        "id": id.to_string(), "type": kind, "guild_id": BOOK_GUILD, "name": name,
        "position": position, "permission_overwrites": overwrites
    })
}

async fn discord_answers(u: &Users, route: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/discord/api/v10/{route}")))
        .respond_with(response)
        .mount(&u.app.mock)
        .await;
}

fn ok(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The bot's user, the Guild's roles and the bot's membership of it: it may
/// see every channel through `@everyone`, and write through its own role.
async fn discord_knows_the_bot(u: &Users) {
    let user = json!({
        "id": BOT, "username": "shelf-test", "discriminator": "0000", "avatar": null,
        "bot": true, "mfa_enabled": true
    });
    discord_answers(u, "users/@me", ok(&user)).await;
    let roles = json!([role(BOOK_GUILD, VIEW), role(BOT_ROLE, SEND)]);
    discord_answers(u, &format!("guilds/{BOOK_GUILD}/roles"), ok(&roles)).await;
    let member = json!({
        "user": user, "roles": [BOT_ROLE], "joined_at": "2026-01-02T03:04:05.000000+00:00",
        "deaf": false, "mute": false, "flags": 0, "nick": null,
        "communication_disabled_until": null
    });
    discord_answers(
        u,
        &format!("guilds/{BOOK_GUILD}/members/{BOT}"),
        ok(&member),
    )
    .await;
}

async fn channels(u: &Users, guild: &Value, bearer: Option<&str>) -> (u16, Value) {
    let path = format!("{}/channels", guild_path(guild));
    let (status, body) = api(&u.app, "GET", &path, bearer, None).await;
    (status, body)
}

async fn a_guild_with_a_bot(pool: PgPool, env: &[(&str, &str)]) -> (Users, Value) {
    let u = users_with_env(pool, env).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0].clone();
    (u, guild)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_channels_the_bot_can_post_in_are_listed(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    discord_knows_the_bot(&u).await;
    let everyone_hidden = overwrite(BOOK_GUILD, 0, 0, VIEW);
    let listed = json!([
        channel(6, 5, "news", 5, &[]),
        channel(1, 0, "general", 0, &[]),
        channel(2, 0, "read-only", 1, &[overwrite(BOOK_GUILD, 0, 0, SEND)]),
        channel(3, 0, "hidden", 2, std::slice::from_ref(&everyone_hidden)),
        channel(
            4,
            0,
            "for-bots",
            3,
            &[everyone_hidden, overwrite(BOT_ROLE, 0, VIEW, 0)]
        ),
        channel(
            5,
            0,
            "invited",
            4,
            &[
                overwrite(BOOK_GUILD, 0, 0, SEND),
                overwrite(BOT, 1, SEND, 0)
            ]
        ),
        channel(7, 2, "voice", 6, &[]),
    ]);
    discord_answers(&u, &format!("guilds/{BOOK_GUILD}/channels"), ok(&listed)).await;

    let (status, body) = channels(&u, &guild, Some(&u.admin)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!([
            { "discord_id": "1", "name": "general" },
            { "discord_id": "4", "name": "for-bots" },
            { "discord_id": "5", "name": "invited" },
            { "discord_id": "6", "name": "news" },
        ])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn channels_are_listed_category_by_category(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    discord_knows_the_bot(&u).await;
    let within = |mut channel: Value, category: u64| {
        channel["parent_id"] = json!(category.to_string());
        channel
    };
    let listed = json!([
        within(channel(1, 0, "b-first", 0, &[]), 20),
        within(channel(2, 0, "a-second", 1, &[]), 10),
        within(channel(3, 0, "b-second", 1, &[]), 20),
        within(channel(4, 0, "a-first", 0, &[]), 10),
        channel(20, 4, "B", 1, &[]),
        channel(10, 4, "A", 0, &[]),
        channel(5, 0, "outside", 7, &[]),
    ]);
    discord_answers(&u, &format!("guilds/{BOOK_GUILD}/channels"), ok(&listed)).await;

    let (status, body) = channels(&u, &guild, Some(&u.admin)).await;
    assert_eq!(status, 200, "{body}");
    let names: Vec<_> = body
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["outside", "a-first", "a-second", "b-first", "b-second"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_discord_refusal_is_a_bad_gateway(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    discord_knows_the_bot(&u).await;
    let refusal = ResponseTemplate::new(403)
        .set_body_json(json!({ "code": 50001, "message": "Missing Access" }));
    discord_answers(&u, &format!("guilds/{BOOK_GUILD}/channels"), refusal).await;

    let (status, body) = channels(&u, &guild, Some(&u.admin)).await;
    assert_eq!((status, &body["code"]), (502, &json!("upstream")), "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_slow_discord_is_a_bad_gateway_not_a_timeout(pool: PgPool) {
    let env = [TOKEN, ("PROVIDER_TIMEOUT_MS", "200")];
    let (u, guild) = a_guild_with_a_bot(pool, &env).await;
    discord_knows_the_bot(&u).await;
    let slow = ok(&json!([])).set_delay(std::time::Duration::from_secs(30));
    discord_answers(&u, &format!("guilds/{BOOK_GUILD}/channels"), slow).await;

    let (status, body) = channels(&u, &guild, Some(&u.admin)).await;
    assert_eq!((status, &body["code"]), (502, &json!("upstream")), "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_token_the_channels_cannot_be_asked(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[]).await;
    let (status, body) = channels(&u, &guild, Some(&u.admin)).await;
    assert_eq!((status, &body["code"]), (502, &json!("upstream")), "{body}");

    let unknown = json!({ "id": "01936f7e-0000-7000-8000-000000000999" });
    let (status, _) = channels(&u, &unknown, Some(&u.admin)).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_the_channels(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    for (bearer, want) in [(None, 401), (Some(u.ann.as_str()), 403)] {
        let (status, _) = channels(&u, &guild, bearer).await;
        assert_eq!(status, want);
    }
    assert!(u.app.mock.received_requests().await.unwrap().is_empty());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn saving_does_not_ask_discord(pool: PgPool) {
    let (u, guild) = a_guild_with_a_bot(pool, &[TOKEN]).await;
    let (status, body) = change_guild(&u, &guild, json!({ "post_channel_id": "42" })).await;
    assert_eq!(status, 200, "{body}");
    assert!(u.app.mock.received_requests().await.unwrap().is_empty());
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
    handle_event(&state, resumed()).await.unwrap();
    state.clock.advance(Duration::hours(3));
    assert_eq!(bot_health(&state).await.0, 200);

    drop_connection(&state);
    state.clock.advance(Duration::minutes(4));
    // Every failed reconnect says so again: the five minutes do not restart.
    drop_connection(&state);
    assert_eq!(bot_health(&state).await.0, 200);
    state.clock.advance(Duration::minutes(2));
    assert_eq!(bot_health(&state).await.0, 503);

    handle_event(&state, resumed()).await.unwrap();
    assert_eq!(bot_health(&state).await.0, 200);
}

/// The live connection is not tested, but building its TLS connector panics
/// when the dependencies leave rustls without exactly one crypto provider.
#[tokio::test]
async fn the_gateway_connector_can_be_built() {
    let _shard = Shard::new(ShardId::ONE, "test-token".into(), Intents::GUILDS);
}

/// Every query on Guilds fails until they are put back: a database that fails
/// for a while.
async fn guilds_table(pool: &PgPool, there: bool) {
    let rename = if there {
        "ALTER TABLE guilds_away RENAME TO guilds"
    } else {
        "ALTER TABLE guilds RENAME TO guilds_away"
    };
    sqlx::query(rename).execute(pool).await.unwrap();
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_events_the_database_fails_on_are_stored_later_in_order(pool: PgPool) {
    let u = users(pool.clone()).await;
    hear(&u, guild_create(CHESS_GUILD, "Chess")).await;
    guilds_table(&pool, false).await;

    let mut intake = Intake::new(u.app.state.clone());
    for event in [
        guild_create(BOOK_GUILD, "Book Club"),
        guild_delete(BOOK_GUILD),
        guild_delete(CHESS_GUILD),
    ] {
        intake.take(event).expect("taken without waiting");
    }
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    guilds_table(&pool, true).await;
    tokio::time::timeout(std::time::Duration::from_secs(20), intake.finish())
        .await
        .expect("stored once the database answers");

    let listed = guilds(&u).await;
    assert_eq!(listed.len(), 2, "{listed:?}");
    // Joined then removed, in that order.
    assert!(listed.iter().all(|guild| guild["left_at"] != Value::Null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_an_event_the_database_rejects_does_not_hold_back_the_next(pool: PgPool) {
    let u = users(pool).await;
    let mut intake = Intake::new(u.app.state.clone());
    let logs = crate::logs::capture();
    // Postgres takes no NUL in text, however often it is asked.
    for event in [
        guild_create(CHESS_GUILD, "Che\0ss"),
        guild_create(BOOK_GUILD, "Book Club"),
    ] {
        intake.take(event).expect("taken");
    }
    tokio::time::timeout(std::time::Duration::from_secs(8), intake.finish())
        .await
        .expect("the rejected event is given up");
    // Given up at once, and reported.
    let errors = crate::logs::errors(&logs);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("Discord event not stored, given up"),
        "{errors:?}"
    );

    let listed = guilds(&u).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["discord_id"], BOOK_GUILD);
}

// What the content and timed post tests share.

async fn create(u: &Users, path: &str, entry: Value) -> Value {
    let (status, body) = api(&u.app, "POST", path, Some(&u.admin), Some(entry)).await;
    assert_eq!(status, 201, "{body}");
    body
}

async fn list(u: &Users, path: &str) -> Vec<Value> {
    let (status, body) = api(&u.app, "GET", path, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().unwrap().clone()
}

async fn a_guild_with_the_bot(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    u
}

const CONFUSED: &str = "https://media2.giphy.com/media/v1.Y2lkPTZjMDliOTUyZDRwN2V5aTgxYTB1bnNtMXAycXM1MjI2MDRreW8zeGNlZGZiOWwwbCZlcD12MV9pbnRlcm5hbF9naWZfYnlfaWQmY3Q9Zw/xT0xeuOy2Fcl9vDGiA/giphy.gif";

/// Run what is due at `at`.
async fn run_at(u: &Users, at: OffsetDateTime) -> Option<OffsetDateTime> {
    u.app.clock.set(at);
    timer::run_due(&u.app.state).await
}

/// The bodies posted to this path of Discord's API, oldest first.
async fn posted_to(app: &TestApp, path: &str) -> Vec<Value> {
    let requests = app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.method.as_str() == "POST" && request.url.path() == path)
        .map(|request| request.body_json().unwrap())
        .collect()
}
