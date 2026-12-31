//! Command replies: what `/cry`, `/meow` and `/fart` answer with, and where.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    BOOK_GUILD, TOKEN,
    commands::{GLOBAL, connect, discord_takes_registrations, guild_menu, registered, runs},
    guild_create, guilds, hear,
};
use super::{CONFUSED, a_guild_with_the_bot, commands::answer_to, create};
use crate::support::{Users, api, users, users_with_env};

const REPLIES: &str = "/discord/command-replies";

/// A reply shown everywhere, as an Admin sends it.
fn everywhere(command: &str, reply: &str) -> Value {
    json!({ "command": command, "reply": reply, "all_guilds": true, "guild_ids": [] })
}

async fn read(u: &Users) -> Value {
    let (status, body) = api(&u.app, "GET", REPLIES, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");
    body
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn replies_are_listed_with_the_commands_that_can_have_them(pool: PgPool) {
    let u = users(pool).await;
    let meow = create(&u, REPLIES, everywhere("meow", " Purr ")).await;
    let first = create(&u, REPLIES, everywhere("cry", "Sniff")).await;
    let second = create(&u, REPLIES, everywhere("cry", "Sniff")).await;

    assert_eq!(meow["command"], "meow");
    assert_eq!(meow["reply"], "Purr");
    let listed = read(&u).await;
    assert_eq!(
        listed["commands"],
        json!([
            { "name": "cry", "fr": "Pleure", "en": "Cries" },
            { "name": "meow", "fr": "Miaule", "en": "Meows" },
            { "name": "fart", "fr": "Lâche un pet", "en": "Farts" },
        ])
    );
    assert_eq!(listed["replies"], json!([first, second, meow]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reply_is_replaced_whole_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    let reply = create(&u, REPLIES, everywhere("cry", "Sniff")).await;
    let one = format!("{REPLIES}/{}", reply["id"].as_str().unwrap());

    let next = everywhere("fart", "Prrt");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        (&body["command"], &body["reply"]),
        (&next["command"], &next["reply"])
    );
    assert_eq!(read(&u).await["replies"], json!([body]));

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(read(&u).await["replies"], json!([]));

    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one, Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_replies(pool: PgPool) {
    let u = users(pool).await;
    let reply = create(&u, REPLIES, everywhere("cry", "Sniff")).await;
    let one = format!("{REPLIES}/{}", reply["id"].as_str().unwrap());
    let next = everywhere("meow", "Purr");
    let calls = [
        ("GET", REPLIES, None),
        ("POST", REPLIES, Some(next.clone())),
        ("PUT", one.as_str(), Some(next)),
        ("DELETE", one.as_str(), None),
    ];
    for (method, path, body) in calls {
        for (bearer, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert_eq!(read(&u).await["replies"], json!([reply]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reply_names_a_command_that_takes_replies_and_has_a_text_that_fits(pool: PgPool) {
    let u = users(pool.clone()).await;
    let kept = create(&u, REPLIES, everywhere("cry", &"🎵".repeat(2000))).await;
    let one = format!("{REPLIES}/{}", kept["id"].as_str().unwrap());

    for reply in [
        // A command of the bot, but one with its own content.
        everywhere("sing", "La"),
        everywhere("bark", "Woof"),
        everywhere("CRY", "Sniff"),
        everywhere("cry", " \n "),
        everywhere("cry", &"a".repeat(2001)),
        json!({ "command": "cry", "reply": "La", "all_guilds": false, "guild_ids": [] }),
    ] {
        for (method, path) in [("POST", REPLIES), ("PUT", one.as_str())] {
            let (status, body) =
                api(&u.app, method, path, Some(&u.admin), Some(reply.clone())).await;
            assert_eq!(
                (status, &body["code"]),
                (422, &json!("validation")),
                "{body}"
            );
        }
    }
    assert_eq!(read(&u).await["replies"], json!([kept]));

    // The database holds the text to the same limits, and takes any command:
    // one this binary does not know is left out of the list.
    for text in [String::new(), "x".repeat(2001)] {
        let refused = insert(&pool, "cry", &text).await.unwrap_err();
        let code = refused
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
        assert_eq!(code.as_deref(), Some("23514"), "{refused}");
    }
    insert(&pool, "bark", "Woof").await.unwrap();
    assert_eq!(read(&u).await["replies"], json!([kept]));
}

/// A row written without the API.
async fn insert(pool: &PgPool, command: &str, reply: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO command_replies (id, command, reply, created_at, updated_at)
         VALUES (gen_random_uuid(), $1, $2, now(), now())",
    )
    .bind(command)
    .bind(reply)
    .execute(pool)
    .await?;
    Ok(())
}

// ---- /cry, /meow and /fart ----------------------------------------------------

const OTHER_GUILD: &str = "100000000000000002";

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_command_posts_its_own_reply(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    for (command, reply) in [
        ("cry", "Sniff @everyone"),
        ("meow", "Purr"),
        ("fart", "Prrt"),
    ] {
        create(&u, REPLIES, everywhere(command, reply)).await;
        assert_eq!(answer_to(&u, runs(command, "fr")).await, reply);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_with_several_replies_posts_one_of_them(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    create(&u, REPLIES, everywhere("cry", "Sniff")).await;
    create(&u, REPLIES, everywhere("cry", "Waah")).await;
    create(&u, REPLIES, everywhere("meow", "Purr")).await;

    for _ in 0..5 {
        let said = answer_to(&u, runs("cry", "fr")).await;
        assert!(["Sniff", "Waah"].contains(&said.as_str()), "{said}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_command_with_nothing_to_say_here_posts_the_confused_gif(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, CONFUSED);

    // Another command's, and one of another Guild.
    hear(&u, guild_create(OTHER_GUILD, "Chess Club")).await;
    let chess = guilds(&u).await[1]["id"].clone();
    create(&u, REPLIES, everywhere("meow", "Purr")).await;
    let elsewhere =
        json!({ "command": "cry", "reply": "Sniff", "all_guilds": false, "guild_ids": [chess] });
    create(&u, REPLIES, elsewhere).await;
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, CONFUSED);

    // An edit is posted at once.
    let book = guilds(&u).await[0]["id"].clone();
    let here =
        json!({ "command": "cry", "reply": "Here", "all_guilds": false, "guild_ids": [book] });
    create(&u, REPLIES, here).await;
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, "Here");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn cry_meow_and_fart_are_registered_in_guilds_only(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    discord_takes_registrations(&u).await;
    connect(&u).await;

    let global = registered(&u, GLOBAL).await[0].to_string();
    for name in ["cry", "meow", "fart"] {
        assert!(!global.contains(&format!("\"{name}\"")), "{global}");
    }
    let menu = &registered(&u, &guild_menu(BOOK_GUILD)).await[0];
    let commands = menu.as_array().unwrap();
    for (name, en, fr) in [
        ("cry", "Cries", "Pleure"),
        ("meow", "Meows", "Miaule"),
        ("fart", "Farts", "Lâche un pet"),
    ] {
        let command = commands.iter().find(|c| c["name"] == name).expect(name);
        assert_eq!(command["description"], en);
        assert_eq!(command["description_localizations"], json!({ "fr": fr }));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edited_or_deleted_command_reply_is_posted_at_once(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    let reply = create(&u, REPLIES, everywhere("cry", "Sniff")).await;
    let one = format!("{REPLIES}/{}", reply["id"].as_str().unwrap());
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, "Sniff");

    let next = everywhere("cry", "Waah");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, "Waah");

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(answer_to(&u, runs("cry", "fr")).await, CONFUSED);
}
