//! Songs: what Admins write for the bot to sing, and where each shows.

use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;

use super::{
    BOOK_GUILD, TOKEN, captured,
    commands::{
        GLOBAL, accepted, connect, discord_hears_back, discord_takes_registrations, guild_menu,
        registered, runs, said,
    },
    guild_create, guild_delete, guilds, hear,
};
use super::{CONFUSED, a_guild_with_the_bot, commands::answer_to, create, list};
use crate::support::{Users, api, until_blocked, users, users_with_env};

const SONGS: &str = "/discord/songs";

/// A Song shown everywhere, as an Admin sends it.
fn everywhere(name: &str, body: &str) -> Value {
    json!({ "name": name, "body": body, "all_guilds": true, "guild_ids": [] })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_created_song_is_listed_by_name(pool: PgPool) {
    let u = users(pool).await;
    let zebra = create(
        &u,
        SONGS,
        everywhere("  zebra march ", " Stripes!\nStripes! "),
    )
    .await;
    let apple = create(&u, SONGS, everywhere("Apple waltz", "Core")).await;

    assert_eq!(zebra["name"], "zebra march");
    assert_eq!(zebra["body"], "Stripes!\nStripes!");
    assert_eq!(zebra["all_guilds"], true);
    assert_eq!(zebra["guild_ids"], json!([]));
    assert_eq!(list(&u, SONGS).await, [apple, zebra]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_is_replaced_whole_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    let song = create(&u, SONGS, everywhere("Apple waltz", "Core")).await;
    let one = format!("{SONGS}/{}", song["id"].as_str().unwrap());

    let next = everywhere("Pear polka", "Stem");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next.clone())).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        (&body["name"], &body["body"]),
        (&next["name"], &next["body"])
    );
    assert_eq!(list(&u, SONGS).await, [body]);

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(list(&u, SONGS).await, [] as [Value; 0]);

    for (method, body) in [("DELETE", None), ("PUT", Some(next))] {
        let (status, answer) = api(&u.app, method, &one, Some(&u.admin), body).await;
        assert_eq!(status, 404, "{method}: {answer}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_admin_reads_or_writes_songs(pool: PgPool) {
    let u = users(pool).await;
    let song = create(&u, SONGS, everywhere("Apple waltz", "Core")).await;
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
    assert_eq!(list(&u, SONGS).await, [song]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_is_unique_ignoring_case(pool: PgPool) {
    let u = users(pool).await;
    create(&u, SONGS, everywhere("Apple waltz", "Core")).await;
    let other = create(&u, SONGS, everywhere("Pear polka", "Stem")).await;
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
    create(&u, SONGS, longest).await;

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
        let code = error
            .as_database_error()
            .and_then(sqlx::error::DatabaseError::code);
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

    let song = create(&u, SONGS, only_in("Apple waltz", &[&chess, &book, &chess])).await;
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
        assert_eq!(
            (status, &body["code"]),
            (422, &json!("validation")),
            "{body}"
        );
    }
    assert_eq!(list(&u, SONGS).await, [] as [Value; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_song_whose_guilds_were_all_deleted_shows_nowhere(pool: PgPool) {
    let u = users(pool).await;
    let (book, _) = two_guilds(&u).await;
    create(&u, SONGS, only_in("Apple waltz", &[&book])).await;

    hear(&u, guild_delete(BOOK_GUILD)).await;
    let path = format!("/discord/guilds/{}", book.as_str().unwrap());
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");

    let song = list(&u, SONGS).await.remove(0);
    assert_eq!(
        (&song["all_guilds"], &song["guild_ids"]),
        (&json!(false), &json!([]))
    );
}

// ---- /sing and /songs ---------------------------------------------------------

/// An Admin and a bot that has joined the Book Club.
/// Someone in the Book Club runs `name`, with what they typed as `song`.
fn command(name: &str, song: Option<&str>, typing: bool) -> String {
    let mut event = captured(&runs(name, "fr"));
    if typing {
        event["d"]["type"] = 4.into();
    }
    if let Some(song) = song {
        event["d"]["data"]["options"] =
            json!([{ "name": "song", "type": 3, "value": song, "focused": typing }]);
    }
    event.to_string()
}

/// What the bot posts in answer to the command.
async fn posted(u: &Users, name: &str, song: Option<&str>) -> String {
    answer_to(u, command(name, song, false)).await
}

/// The names suggested while `typed` is typed.
async fn suggested(u: &Users, typed: &str) -> Vec<String> {
    u.app.mock.reset().await;
    discord_hears_back(u, accepted()).await;
    hear(u, command("sing", Some(typed), true)).await;
    let said = said(u).await;
    let choices = said[0].2["data"]["choices"].as_array().unwrap();
    choices
        .iter()
        .map(|choice| choice["value"].as_str().unwrap().to_owned())
        .collect()
}

async fn song(u: &Users, name: &str, body: &str) -> Value {
    create(
        u,
        SONGS,
        json!({ "name": name, "body": body, "all_guilds": true, "guild_ids": [] }),
    )
    .await
}

/// A Song shown only in the Chess Club.
async fn song_of_elsewhere(u: &Users, name: &str) {
    hear(u, guild_create(OTHER_GUILD, "Chess Club")).await;
    let chess = guilds(u).await[1]["id"].clone();
    create(u, SONGS, only_in(name, &[&chess])).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sing_posts_the_named_song(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song(&u, "Apple waltz", "Round the core").await;
    song(&u, "Pear polka", "Stem and all @everyone").await;

    for typed in ["Pear polka", " PEAR POLKA "] {
        assert_eq!(
            posted(&u, "sing", Some(typed)).await,
            "Stem and all @everyone"
        );
    }
    assert_eq!(
        said(&u).await[1].2["allowed_mentions"],
        json!({ "parse": [] })
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sing_picks_a_song_shown_here_when_none_or_an_unknown_one_is_named(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song(&u, "Apple waltz", "Round the core").await;
    // Not shown here, so as unknown as no Song at all.
    song_of_elsewhere(&u, "Rook rag").await;

    for typed in [None, Some("Nothing"), Some("Rook rag")] {
        assert_eq!(
            posted(&u, "sing", typed).await,
            "Round the core",
            "{typed:?}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_nothing_to_say_the_bot_posts_the_confused_gif(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song_of_elsewhere(&u, "Rook rag").await;

    assert_eq!(posted(&u, "sing", None).await, CONFUSED);
    assert_eq!(posted(&u, "songs", None).await, CONFUSED);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn songs_lists_those_shown_here_by_name(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song(&u, "pear polka", "Stem").await;
    song(&u, "Apple waltz", "Core").await;
    song_of_elsewhere(&u, "Rook rag").await;

    assert_eq!(posted(&u, "songs", None).await, "Apple waltz\npear polka");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_list_too_long_for_one_message_says_how_many_are_left_out(pool: PgPool) {
    let u = a_guild_with_the_bot(pool.clone()).await;
    sqlx::query(
        "INSERT INTO songs (id, name, body, created_at, updated_at)
         SELECT gen_random_uuid(), lpad(n::text, 50, '0'), 'La', now(), now()
         FROM generate_series(1, 60) n",
    )
    .execute(&pool)
    .await
    .unwrap();

    let list = posted(&u, "songs", None).await;
    assert!(list.chars().count() <= 2000, "{list}");
    // 38 names of 50 and their line breaks fit before the last line.
    let lines: Vec<&str> = list.lines().collect();
    assert_eq!(lines.len(), 39);
    assert_eq!(lines[38], "… et 22 de plus");
    assert!(lines[..38].iter().all(|line| line.len() == 50));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sing_suggests_the_names_shown_here_those_starting_with_what_is_typed_first(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song(&u, "Apple été", "1").await;
    song(&u, "Été sec", "2").await;
    song(&u, "Pear polka", "3").await;
    song_of_elsewhere(&u, "Été ailleurs").await;

    assert_eq!(suggested(&u, "ete").await, ["Été sec", "Apple été"]);
    assert_eq!(
        suggested(&u, "").await,
        ["Apple été", "Été sec", "Pear polka"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_is_sung_at_once(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    let apple = song(&u, "Apple waltz", "Old words").await;
    let one = format!("{SONGS}/{}", apple["id"].as_str().unwrap());
    assert_eq!(posted(&u, "sing", None).await, "Old words");

    let next = everywhere("Apple waltz", "New words");
    let (status, body) = api(&u.app, "PUT", &one, Some(&u.admin), Some(next)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(posted(&u, "sing", None).await, "New words");

    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(posted(&u, "sing", None).await, CONFUSED);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_change_the_api_did_not_make_is_sung_after_5_minutes(pool: PgPool) {
    let u = a_guild_with_the_bot(pool.clone()).await;
    song(&u, "Apple waltz", "Old words").await;
    sqlx::query("UPDATE songs SET body = 'New words'")
        .execute(&pool)
        .await
        .unwrap();

    u.app.clock.advance(Duration::minutes(4));
    assert_eq!(posted(&u, "sing", None).await, "Old words");
    u.app.clock.advance(Duration::minutes(1));
    assert_eq!(posted(&u, "sing", None).await, "New words");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reload_that_fails_keeps_what_was_read(pool: PgPool) {
    let u = a_guild_with_the_bot(pool.clone()).await;
    song(&u, "Apple waltz", "Old words").await;
    sqlx::query("ALTER TABLE songs RENAME TO away")
        .execute(&pool)
        .await
        .unwrap();

    u.app.clock.advance(Duration::minutes(5));
    assert_eq!(posted(&u, "sing", None).await, "Old words");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_deleted_guild_that_comes_back_gets_none_of_its_songs(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    let book = guilds(&u).await[0]["id"].clone();
    create(&u, SONGS, only_in("Apple waltz", &[&book])).await;
    assert_eq!(posted(&u, "sing", None).await, "La");

    hear(&u, guild_delete(BOOK_GUILD)).await;
    let path = format!("/discord/guilds/{}", book.as_str().unwrap());
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;
    assert_eq!(status, 204, "{body}");
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;

    assert_eq!(posted(&u, "sing", None).await, CONFUSED);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sing_and_songs_are_registered_in_guilds_only(pool: PgPool) {
    let u = users_with_env(pool, &[TOKEN]).await;
    discord_takes_registrations(&u).await;
    connect(&u).await;

    let global = registered(&u, GLOBAL).await[0].to_string();
    for name in ["sing", "songs"] {
        assert!(!global.contains(&format!("\"{name}\"")), "{global}");
    }
    let menu = &registered(&u, &guild_menu(BOOK_GUILD)).await[0];
    assert_eq!(menu[0]["name"], "sing");
    assert_eq!(menu[0]["description"], "Sings a song");
    assert_eq!(
        menu[0]["description_localizations"],
        json!({ "fr": "Chante une chanson" })
    );
    let option = &menu[0]["options"][0];
    assert_eq!(option["name"], "song");
    assert_eq!(option["autocomplete"], true);
    assert_ne!(option["required"], true);
    assert_eq!(
        option["description_localizations"]["fr"],
        "La chanson à chanter"
    );
    assert_eq!(menu[1]["name"], "songs");
    assert_eq!(
        menu[1]["description_localizations"]["fr"],
        "Liste les chansons"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_guild_deleted_while_a_song_is_replaced_refuses_it_without_a_deadlock(pool: PgPool) {
    let u = users_with_env(pool.clone(), &[TOKEN]).await;
    hear(&u, guild_create(BOOK_GUILD, "Book Club")).await;
    let guild = guilds(&u).await[0]["id"].clone();
    let mut song = everywhere("Tune", "La la la");
    song["all_guilds"] = false.into();
    song["guild_ids"] = json!([guild]);
    let held = create(&u, SONGS, song.clone()).await;
    let one = format!("{SONGS}/{}", held["id"].as_str().unwrap());

    // The first half of a Guild's deletion, then the rest once the write waits.
    let mut deletion = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM guilds FOR UPDATE")
        .execute(&mut *deletion)
        .await
        .unwrap();
    let replacing = api(&u.app, "PUT", &one, Some(&u.admin), Some(song));
    let deleting = async {
        until_blocked(&pool, "the replacement").await;
        sqlx::query("DELETE FROM guilds")
            .execute(&mut *deletion)
            .await
            .expect("no deadlock");
        deletion.commit().await.unwrap();
    };
    let ((status, body), ()) = tokio::join!(replacing, deleting);

    assert_eq!(status, 422, "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn sing_finds_a_name_typed_without_its_accents(pool: PgPool) {
    let u = a_guild_with_the_bot(pool).await;
    song(&u, "Été indien", "Sun").await;
    song(&u, "Ete indien", "Plain").await;
    song(&u, "Forêt", "Trees").await;

    assert_eq!(posted(&u, "sing", Some("été INDIEN")).await, "Sun");
    assert_eq!(posted(&u, "sing", Some("ete indien")).await, "Plain");
    for _ in 0..5 {
        assert_eq!(posted(&u, "sing", Some("foret")).await, "Trees");
    }
}
