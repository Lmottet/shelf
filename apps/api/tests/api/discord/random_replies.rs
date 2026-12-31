//! Random replies: what the bot posts now and then after a message.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    BOOK_GUILD, guild_create, guilds, hear,
    reactions::{message, reacting, replies},
};
use super::{create, list};
use crate::support::{Users, api, users};

const RANDOM_REPLIES: &str = "/discord/random-replies";
/// A message id that draws a Random reply, and one that does not.
const DRAWS: &str = "600000000000000094";
const DOES_NOT: &str = "600000000000000001";

/// A Random reply shown everywhere, as an Admin sends it.
fn everywhere(reply: &str) -> Value {
    json!({ "reply": reply, "all_guilds": true, "guild_ids": [] })
}

async fn hears(u: &Users, id: &str, content: &str) {
    let mut event = message(content);
    event["d"]["id"] = id.into();
    hear(u, event.to_string()).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_message_that_draws_gets_a_random_reply_whatever_it_says(pool: PgPool) {
    let u = reacting(pool).await;
    // Read before the edit, so the edit has to reach the bot.
    hears(&u, DRAWS, "nothing yet").await;
    create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;

    hears(&u, DOES_NOT, "the weather").await;
    hears(&u, DRAWS, "the weather").await;

    assert_eq!(replies(&u).await, ["So it goes"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn any_other_reaction_comes_first(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;
    let trigger = json!({
        "keywords": ["teapot"], "reply": "Milk first", "all_guilds": true, "guild_ids": [],
    });
    let (status, body) = api(
        &u.app,
        "POST",
        "/discord/triggers",
        Some(&u.admin),
        Some(trigger),
    )
    .await;
    assert_eq!(status, 201, "{body}");

    hears(&u, DRAWS, "coucou").await;
    hears(&u, DRAWS, "a teapot").await;

    assert_eq!(replies(&u).await, ["Coucou !", "Milk first"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_shared_link_gets_nothing(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;

    hears(&u, DRAWS, "https://example.test/a <https://example.test/b>").await;

    assert_eq!(replies(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_same_message_always_gets_the_same_one(pool: PgPool) {
    let u = reacting(pool).await;
    create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;
    create(&u, RANDOM_REPLIES, everywhere("And so on")).await;

    for _ in 0..4 {
        hears(&u, DRAWS, "the weather").await;
    }

    let said = replies(&u).await;
    assert_eq!(said.len(), 4);
    assert!(said.iter().all(|reply| *reply == said[0]), "{said:?}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_random_reply_shows_only_in_its_guilds(pool: PgPool) {
    let u = reacting(pool).await;
    hear(&u, guild_create("100000000000000003", "Chess Club")).await;
    let other = guilds(&u)
        .await
        .into_iter()
        .find(|guild| guild["discord_id"] != BOOK_GUILD)
        .unwrap();
    let mut reply = everywhere("So it goes");
    reply["all_guilds"] = false.into();
    reply["guild_ids"] = json!([other["id"]]);
    create(&u, RANDOM_REPLIES, reply).await;

    hears(&u, DRAWS, "the weather").await;

    assert_eq!(replies(&u).await, [""; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_random_reply_is_replaced_whole_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    let reply = create(&u, RANDOM_REPLIES, everywhere(" So it goes ")).await;
    assert_eq!(reply["reply"], "So it goes");
    assert_eq!(list(&u, RANDOM_REPLIES).await, std::slice::from_ref(&reply));
    let one = format!("{RANDOM_REPLIES}/{}", reply["id"].as_str().unwrap());

    let next = everywhere("And so on");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["reply"], next["reply"]);
    assert_eq!(list(&u, RANDOM_REPLIES).await, [body]);

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(list(&u, RANDOM_REPLIES).await, [] as [Value; 0]);

    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one, Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_random_replies(pool: PgPool) {
    let u = users(pool).await;
    let reply = create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;
    let one = format!("{RANDOM_REPLIES}/{}", reply["id"].as_str().unwrap());
    let next = everywhere("And so on");
    let calls = [
        ("GET", RANDOM_REPLIES, None),
        ("POST", RANDOM_REPLIES, Some(next.clone())),
        ("PUT", one.as_str(), Some(next)),
        ("DELETE", one.as_str(), None),
    ];
    for (method, path, body) in calls {
        for (bearer, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert_eq!(list(&u, RANDOM_REPLIES).await, [reply]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_random_reply_is_held_to_its_limits(pool: PgPool) {
    let u = users(pool.clone()).await;
    create(&u, RANDOM_REPLIES, everywhere(&"🎵".repeat(2000))).await;
    for text in [" ".to_owned(), "a".repeat(2001)] {
        let (status, body) = api(
            &u.app,
            "POST",
            RANDOM_REPLIES,
            Some(&u.admin),
            Some(everywhere(&text)),
        )
        .await;
        assert_eq!(status, 422, "{body}");
    }

    // The database says the same.
    for text in [String::new(), "x".repeat(2001)] {
        let refused = sqlx::query(
            "INSERT INTO random_replies (id, reply, created_at, updated_at)
             VALUES (gen_random_uuid(), $1, now(), now())",
        )
        .bind(&text)
        .execute(&pool)
        .await;
        let error = refused.unwrap_err();
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
        assert_eq!(code.as_deref(), Some("23514"), "{error}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edited_or_deleted_random_reply_reaches_the_bot_at_once(pool: PgPool) {
    let u = reacting(pool).await;
    let reply = create(&u, RANDOM_REPLIES, everywhere("So it goes")).await;
    let one = format!("{RANDOM_REPLIES}/{}", reply["id"].as_str().unwrap());
    hears(&u, DRAWS, "the weather").await;

    let next = everywhere("And so on");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next)).await;
    assert_eq!(status, 200, "{body}");
    hears(&u, DRAWS, "the weather").await;

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    hears(&u, DRAWS, "the weather").await;

    assert_eq!(replies(&u).await, ["So it goes", "And so on"]);
}
