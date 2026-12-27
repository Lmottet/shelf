//! Songs: what Admins write for the bot to sing, and where each shows.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{BOOK_GUILD, guild_create, guild_delete, guilds, hear};
use crate::support::{Users, api, users};

const SONGS: &str = "/discord/songs";

/// A Song shown everywhere, as an Admin sends it.
fn everywhere(name: &str, body: &str) -> Value {
    json!({ "name": name, "body": body, "all_guilds": true, "guild_ids": [] })
}

async fn create(u: &Users, song: Value) -> Value {
    let (status, body) = api(&u.app, "POST", SONGS, Some(&u.admin), Some(song)).await;
    assert_eq!(status, 201, "{body}");
    body
}

async fn list(u: &Users) -> Vec<Value> {
    let (status, body) = api(&u.app, "GET", SONGS, Some(&u.admin), None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().unwrap().clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_created_song_is_listed_by_name(pool: PgPool) {
    let u = users(pool).await;
    let zebra = create(&u, everywhere("  zebra march ", " Stripes!\nStripes! ")).await;
    let apple = create(&u, everywhere("Apple waltz", "Core")).await;

    assert_eq!(zebra["name"], "zebra march");
    assert_eq!(zebra["body"], "Stripes!\nStripes!");
    assert_eq!(zebra["all_guilds"], true);
    assert_eq!(zebra["guild_ids"], json!([]));
    assert_eq!(list(&u).await, [apple, zebra]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_is_replaced_whole_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    let song = create(&u, everywhere("Apple waltz", "Core")).await;
    let one = format!("{SONGS}/{}", song["id"].as_str().unwrap());

    let next = everywhere("Pear polka", "Stem");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((&body["name"], &body["body"]), (&next["name"], &next["body"]));
    assert_eq!(list(&u).await, [body]);

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(list(&u).await, [] as [Value; 0]);

    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one, Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_songs(pool: PgPool) {
    let u = users(pool).await;
    let song = create(&u, everywhere("Apple waltz", "Core")).await;
    let one = format!("{SONGS}/{}", song["id"].as_str().unwrap());
    let next = everywhere("Pear polka", "Stem");
    let calls = [
        ("GET", SONGS, None),
        ("POST", SONGS, Some(next.clone())),
        ("PUT", one.as_str(), Some(next)),
        ("DELETE", one.as_str(), None),
    ];
    for (method, path, body) in calls {
        for (bearer, expected) in [(None, 401), (Some(u.ann.as_str()), 403)] {
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, expected, "{method} {path}: {answer}");
        }
    }
    assert_eq!(list(&u).await, [song]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_is_unique_ignoring_case(pool: PgPool) {
    let u = users(pool).await;
    create(&u, everywhere("Apple waltz", "Core")).await;
    let other = create(&u, everywhere("Pear polka", "Stem")).await;
    let one = format!("{SONGS}/{}", other["id"].as_str().unwrap());

    let taken = everywhere("APPLE WALTZ", "Again");
    for (method, path) in [("POST", SONGS), ("PUT", one.as_str())] {
        let (status, body) = api(&u.app, method, path, Some(&u.admin), Some(taken.clone())).await;
        assert_eq!((status, &body["code"]), (409, &json!("conflict")), "{body}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn texts_are_held_to_their_limits(pool: PgPool) {
    let u = users(pool.clone()).await;
    // Characters, not bytes or UTF-16 units.
    let longest = everywhere(&"é".repeat(50), &"🎵".repeat(2000));
    create(&u, longest).await;

    for song in [
        everywhere("  ", "Core"),
        everywhere(&"a".repeat(51), "Core"),
        everywhere("two\nlines", "Core"),
        everywhere("Apple", " \n "),
        everywhere("Apple", &"a".repeat(2001)),
    ] {
        let (status, body) = api(&u.app, "POST", SONGS, Some(&u.admin), Some(song)).await;
        assert_eq!(status, 422, "{body}");
    }

    // The database says the same.
    for (name, body) in [
        (String::new(), "x".to_owned()),
        ("a".repeat(51), "x".to_owned()),
        ("b".to_owned(), String::new()),
        ("c".to_owned(), "x".repeat(2001)),
    ] {
        let refused = sqlx::query(
            "INSERT INTO songs (id, name, body, created_at, updated_at)
             VALUES (gen_random_uuid(), $1, $2, now(), now())",
        )
        .bind(name)
        .bind(body)
        .execute(&pool)
        .await;
        let error = refused.unwrap_err();
        let code = error.as_database_error().and_then(|e| e.code());
        assert_eq!(code.as_deref(), Some("23514"), "{error}");
    }
}

/// A Song shown only in these Guilds.
fn only_in(name: &str, guild_ids: &[&Value]) -> Value {
    json!({ "name": name, "body": "La", "all_guilds": false, "guild_ids": guild_ids })
}

/// The Ids of two Guilds, the bot having joined both.
async fn two_guilds(u: &Users) -> (Value, Value) {
    hear(u, guild_create(BOOK_GUILD, "Book Club")).await;
    hear(u, guild_create(OTHER_GUILD, "Chess Club")).await;
    let guilds = guilds(u).await;
    (guilds[0]["id"].clone(), guilds[1]["id"].clone())
}

const OTHER_GUILD: &str = "100000000000000002";

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_is_shown_in_the_chosen_guilds(pool: PgPool) {
    let u = users(pool).await;
    let (book, chess) = two_guilds(&u).await;

    let song = create(&u, only_in("Apple waltz", &[&chess, &book, &chess])).await;
    assert_eq!(song["all_guilds"], false);
    assert_eq!(song["guild_ids"], json!([book, chess]));

    // All of them: the list is not kept.
    let mut widened = only_in("Apple waltz", &[&book]);
    widened["all_guilds"] = true.into();
    let one = format!("{SONGS}/{}", song["id"].as_str().unwrap());
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(widened)).await;
    assert_eq!((status, &body["guild_ids"]), (200, &json!([])), "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_scope_names_at_least_one_existing_guild(pool: PgPool) {
    let u = users(pool).await;
    let unknown = json!("01936f7e-0000-7000-8000-000000000999");
    for song in [only_in("Apple", &[]), only_in("Apple", &[&unknown])] {
        let (status, body) = api(&u.app, "POST", SONGS, Some(&u.admin), Some(song)).await;
        assert_eq!((status, &body["code"]), (422, &json!("validation")), "{body}");
    }
    assert_eq!(list(&u).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_whose_guilds_were_all_deleted_shows_nowhere(pool: PgPool) {
    let u = users(pool).await;
    let (book, _) = two_guilds(&u).await;
    create(&u, only_in("Apple waltz", &[&book])).await;

    hear(&u, guild_delete(BOOK_GUILD)).await;
    let path = format!("/discord/guilds/{}", book.as_str().unwrap());
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");

    let song = list(&u).await.remove(0);
    assert_eq!(
        (&song["all_guilds"], &song["guild_ids"]),
        (&json!(false), &json!([]))
    );
}
