//! Reactions: what the bot does after a message, on its own.

use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, format_description::well_known::Rfc3339};
use wiremock::{Mock, ResponseTemplate, matchers::method};

use super::{BOOK_GUILD, TOKEN, captured, change_guild, guild_create, guilds, hear};
use super::{
    create, posted_to,
    triggers::{TRIGGERS, everywhere},
};
use crate::support::{Users, users_with_env};

const MESSAGES: &str = "/discord/api/v10/channels/400000000000000001/messages";
const MESSAGE: &str = "600000000000000001";

/// The bot in one Guild with Reactions on, Discord taking what it posts.
pub(super) async fn reacting(pool: PgPool) -> Users {
    let u = users_with_env(pool, &[TOKEN]).await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&u.app.mock)
        .await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    switch_reactions(&u, true).await;
    u
}

pub(super) async fn switch_reactions(u: &Users, on: bool) {
    let guild = guilds(u).await[0].clone();
    let (status, body) = change_guild(u, &guild, json!({ "reactions_enabled": on })).await;
    assert_eq!(status, 200, "{body}");
}

/// The captured message event, holding this text.
pub(super) fn message(content: &str) -> Value {
    let mut event = captured(include_str!("events/message_create.json"));
    event["d"]["content"] = content.into();
    event
}

/// The bodies the bot posted in the channel, oldest first.
pub(super) async fn posted(u: &Users) -> Vec<Value> {
    posted_to(&u.app, MESSAGES).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_greeting_is_echoed_once_and_notifies_nobody(pool: PgPool) {
    let u = reacting(pool).await;
    hear(&u, message("salut tout le monde").to_string()).await;

    let sent = json!({
        "content": "Salut !",
        "nonce": MESSAGE,
        "enforce_nonce": true,
        "allowed_mentions": { "parse": [] },
    });
    assert_eq!(posted(&u).await, [sent]);
}

/// The texts the bot posted, oldest first.
pub(super) async fn replies(u: &Users) -> Vec<String> {
    let posted = posted(u).await;
    let texts = posted.iter().map(|body| body["content"].as_str().unwrap());
    texts.map(str::to_owned).collect()
}

async fn hears(u: &Users, content: &str) {
    hear(u, message(content).to_string()).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_message_holding_a_keyword_gets_the_reply_at_once(pool: PgPool) {
    let u = reacting(pool).await;
    // Read before the edit, so the edit has to reach the bot.
    hears(&u, "the teapot").await;
    create(
        &u,
        TRIGGERS,
        everywhere(&["teapot", "été brûlant"], "Milk first"),
    )
    .await;

    hears(&u, "an ETE  BRULANT, then").await;
    hears(&u, "two teapots").await;

    assert_eq!(replies(&u).await, ["Milk first"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_greeting_comes_before_a_trigger(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;

    hears(&u, "coucou teapot").await;

    assert_eq!(replies(&u).await, ["Coucou !"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_name_of_a_custom_emoji_is_no_keyword(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;

    hears(
        &u,
        "so <:teapot:700000000000000001> <a:teapot:700000000000000002>",
    )
    .await;
    assert_eq!(replies(&u).await, [""; 0]);

    hears(&u, "<:teapot:700000000000000001>teapot").await;
    assert_eq!(replies(&u).await, ["Milk first"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn links_are_invisible(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, TRIGGERS, everywhere(&["example"], "Seen")).await;

    hear(
        &u,
        include_str!("events/message_create_link.json").to_owned(),
    )
    .await;
    assert_eq!(replies(&u).await, [""; 0]);

    hears(&u, "https://example.test salut").await;
    assert_eq!(replies(&u).await, ["Salut !"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_of_several_triggers_is_picked_by_the_message_id(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;
    create(&u, TRIGGERS, everywhere(&["teapot"], "Tea first")).await;

    hears(&u, "teapot").await;
    hears(&u, "teapot").await;

    let replies = replies(&u).await;
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0], replies[1]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_trigger_answers_only_in_its_guilds(pool: PgPool) {
    let u = reacting(pool).await;
    hear(&u, guild_create("100000000000000003", "Chess Club")).await;
    let other = guilds(&u)
        .await
        .into_iter()
        .find(|guild| guild["discord_id"] != BOOK_GUILD)
        .unwrap();
    let mut trigger = everywhere(&["teapot"], "Milk first");
    trigger["all_guilds"] = false.into();
    trigger["guild_ids"] = json!([other["id"]]);
    create(&u, TRIGGERS, trigger).await;

    hears(&u, "teapot").await;

    assert_eq!(replies(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn nothing_is_said_where_reactions_are_off(pool: PgPool) {
    let u = reacting(pool).await;
    switch_reactions(&u, false).await;

    hears(&u, "salut").await;

    assert_eq!(replies(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn bots_webhooks_direct_and_system_messages_are_ignored(pool: PgPool) {
    let u = reacting(pool).await;
    let mut bot = message("salut");
    bot["d"]["author"]["bot"] = true.into();
    let mut webhook = message("salut");
    webhook["d"]["webhook_id"] = "700000000000000009".into();
    let mut direct = message("salut");
    let fields = direct["d"].as_object_mut().unwrap();
    fields.remove("guild_id");
    fields.remove("member");
    // A thread's creation is told with its name as content.
    let mut thread = message("salut");
    thread["d"]["type"] = 18.into();

    for event in [bot, webhook, direct, thread] {
        hear(&u, event.to_string()).await;
    }

    assert_eq!(replies(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn what_follows_di_is_repeated_every_time(pool: PgPool) {
    let u = reacting(pool).await;

    hears(&u, "un dimanche matin").await;
    hears(&u, "un dimanche matin").await;

    assert_eq!(replies(&u).await, ["MANCHE !", "MANCHE !"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn greetings_and_triggers_come_before_the_repeater(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;

    hears(&u, "coucou dimanche").await;
    hears(&u, "teapot dimanche").await;

    assert_eq!(replies(&u).await, ["Coucou !", "Milk first"]);
}

/// Where the eyes go on the captured message.
const EYES: &str = "/discord/api/v10/channels/400000000000000001/messages/600000000000000001/reactions/%F0%9F%91%80/@me";

const EDIT: &str = include_str!("events/message_update_edit.json");

/// The captured edit, its text changed this long before the app's now.
pub(super) fn edited_ago(u: &Users, ago: Duration) -> Value {
    let mut event = captured(EDIT);
    let at = u.app.clock.now() - ago;
    event["d"]["edited_timestamp"] = at.format(&Rfc3339).unwrap().into();
    event
}

/// [`reacting`], Discord taking reactions too.
async fn watching(pool: PgPool) -> Users {
    let u = reacting(pool).await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&u.app.mock)
        .await;
    u
}

/// What the bot did in channels: each call's method and path.
async fn done(u: &Users) -> Vec<String> {
    let requests = u.app.mock.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.url.path().contains("/channels/400000000000000001/"))
        .map(|request| format!("{} {}", request.method, request.url.path()))
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edited_message_gets_the_eyes_and_no_reply(pool: PgPool) {
    let u = watching(pool).await;
    let mut edit = edited_ago(&u, Duration::ZERO);
    // Every Reaction to a new message stays out of it.
    edit["d"]["content"] = "salut dimanche".into();

    hear(&u, edit.to_string()).await;

    assert_eq!(done(&u).await, [format!("PUT {EYES}")]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_link_preview_appearing_is_not_an_edit(pool: PgPool) {
    let u = watching(pool).await;

    hear(
        &u,
        include_str!("events/message_update_preview.json").to_owned(),
    )
    .await;

    assert_eq!(done(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn edits_by_bots_and_webhooks_and_in_direct_messages_get_nothing(pool: PgPool) {
    let u = watching(pool).await;
    let mut bot = edited_ago(&u, Duration::ZERO);
    bot["d"]["author"]["bot"] = true.into();
    let mut webhook = edited_ago(&u, Duration::ZERO);
    webhook["d"]["webhook_id"] = "700000000000000009".into();
    let mut direct = edited_ago(&u, Duration::ZERO);
    let fields = direct["d"].as_object_mut().unwrap();
    fields.remove("guild_id");
    fields.remove("member");

    for event in [bot, webhook, direct] {
        hear(&u, event.to_string()).await;
    }

    assert_eq!(done(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn no_eyes_where_reactions_are_off(pool: PgPool) {
    let u = watching(pool).await;
    switch_reactions(&u, false).await;

    let edit = edited_ago(&u, Duration::ZERO);
    hear(&u, edit.to_string()).await;

    assert_eq!(done(&u).await, [""; 0]);
}

/// Discord dates the last edit on every later update, a pin's for one.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_six_hours_old_is_not_reacted_to(pool: PgPool) {
    let u = watching(pool).await;

    let old = edited_ago(&u, Duration::hours(6) + Duration::MINUTE);
    hear(&u, old.to_string()).await;
    assert_eq!(done(&u).await, [""; 0]);

    let recent = edited_ago(&u, Duration::hours(6) - Duration::MINUTE);
    hear(&u, recent.to_string()).await;
    assert_eq!(done(&u).await, [format!("PUT {EYES}")]);
}
