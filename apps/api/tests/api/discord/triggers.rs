//! Triggers: what Admins write. What the bot says to a message holding one is
//! in `reactions`.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    create, hear, list,
    reactions::{message, reacting, replies},
};
use crate::support::{api, users};

pub(super) const TRIGGERS: &str = "/discord/triggers";

/// A Trigger shown everywhere, as an Admin sends it.
pub(super) fn everywhere(keywords: &[&str], reply: &str) -> Value {
    json!({ "keywords": keywords, "reply": reply, "all_guilds": true, "guild_ids": [] })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_trigger_is_replaced_whole_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    let trigger = create(
        &u,
        TRIGGERS,
        everywhere(&[" teapot ", "teapot"], " Milk first "),
    )
    .await;
    assert_eq!(trigger["keywords"], json!(["teapot"]));
    assert_eq!(trigger["reply"], "Milk first");
    assert_eq!(list(&u, TRIGGERS).await, std::slice::from_ref(&trigger));
    let one = format!("{TRIGGERS}/{}", trigger["id"].as_str().unwrap());

    let next = everywhere(&["kettle", "mug"], "Water first");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["keywords"], next["keywords"]);
    assert_eq!(list(&u, TRIGGERS).await, [body]);

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(list(&u, TRIGGERS).await, [] as [Value; 0]);

    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one, Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_triggers(pool: PgPool) {
    let u = users(pool).await;
    let trigger = create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;
    let one = format!("{TRIGGERS}/{}", trigger["id"].as_str().unwrap());
    let next = everywhere(&["kettle"], "Water first");
    let calls = [
        ("GET", TRIGGERS, None),
        ("POST", TRIGGERS, Some(next.clone())),
        ("PUT", one.as_str(), Some(next)),
        ("DELETE", one.as_str(), None),
    ];
    for (method, path, body) in calls {
        for (bearer, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert_eq!(list(&u, TRIGGERS).await, [trigger]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn keywords_and_replies_are_held_to_their_limits(pool: PgPool) {
    let u = users(pool.clone()).await;
    // Twenty different keywords of 100 characters: a repeat would be dropped.
    let longest: Vec<String> = (0..20)
        .map(|n| format!("{n:02}{}", "é".repeat(98)))
        .collect();
    let longest: Vec<&str> = longest.iter().map(String::as_str).collect();
    let kept = create(&u, TRIGGERS, everywhere(&longest, &"🎵".repeat(2000))).await;
    assert_eq!(kept["keywords"].as_array().unwrap().len(), 20);

    let many: Vec<String> = (0..21).map(|n| format!("word {n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for trigger in [
        everywhere(&[], "Reply"),
        everywhere(&many, "Reply"),
        everywhere(&["a"], "Reply"),
        everywhere(&[&"a".repeat(101)], "Reply"),
        everywhere(&["two\nlines"], "Reply"),
        everywhere(&["https://example.test"], "Reply"),
        everywhere(&["<:cat:123>"], "Reply"),
        everywhere(&["teapot"], " "),
        everywhere(&["teapot"], &"a".repeat(2001)),
    ] {
        let (status, body) = api(&u.app, "POST", TRIGGERS, Some(&u.admin), Some(trigger)).await;
        assert_eq!(status, 422, "{body}");
    }

    // The database says the same.
    for (keywords, reply) in [
        ("{}", "x".to_owned()),
        ("{a}", "x".to_owned()),
        ("{ab,NULL}", "x".to_owned()),
        ("{ab}", String::new()),
        ("{ab}", "x".repeat(2001)),
    ] {
        let refused = sqlx::query(
            "INSERT INTO triggers (id, keywords, reply, created_at, updated_at)
             VALUES (gen_random_uuid(), $1::text[], $2, now(), now())",
        )
        .bind(keywords)
        .bind(reply)
        .execute(&pool)
        .await;
        let error = refused.unwrap_err();
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
        assert_eq!(code.as_deref(), Some("23514"), "{keywords}: {error}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edited_or_deleted_trigger_reaches_the_bot_at_once(pool: PgPool) {
    let u = reacting(pool).await;
    let trigger = create(&u, TRIGGERS, everywhere(&["teapot"], "Milk first")).await;
    let one = format!("{TRIGGERS}/{}", trigger["id"].as_str().unwrap());
    hear(&u, message("a teapot").to_string()).await;

    let next = everywhere(&["teapot"], "Water first");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next)).await;
    assert_eq!(status, 200, "{body}");
    hear(&u, message("a teapot").to_string()).await;

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    hear(&u, message("a teapot").to_string()).await;

    assert_eq!(replies(&u).await, ["Milk first", "Water first"]);
}
