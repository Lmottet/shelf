//! A write builds its answer on its own transaction's connection. One that
//! asked the pool for a second connection while still holding the first could
//! exhaust it under load; with a pool of one it fails every time.

use std::time::Duration;

use crate::{blog::blog, support::*};
use serde_json::{Value, json};
use sqlx::{ConnectOptions, PgPool, postgres::PgPoolOptions};

/// The test's database through a pool that has a single connection.
async fn single_connection(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_a_discord_link_takes_a_single_connection(pool: PgPool) {
    let u = users(single_connection(&pool).await).await;
    sqlx::query(
        "INSERT INTO discord_link_requests (token_hash, discord_id, discord_name, expires_at)
         VALUES (sha256(convert_to('token', 'UTF8')), 1, 'Someone', '2100-01-01Z')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let body = Some(json!({ "token": "token" }));
    let path = "/discord/link-requests/confirm";
    let (status, answer) = api(&u.app, "POST", path, Some(&u.ann), body).await;
    assert_eq!(status, 204, "{answer}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn writes_answer_on_a_single_connection(pool: PgPool) {
    let blog = blog(single_connection(&pool).await).await;
    let u = &blog.u;
    let call = async |method: &str, path: String, bearer: &str, body: Value, want: u16| {
        let body = (!body.is_null()).then_some(body);
        let (status, answer) = api(&u.app, method, &path, Some(bearer), body).await;
        assert_eq!(status, want, "{method} {path}: {answer}");
        answer
    };
    let id = |v: &Value| v["id"].as_str().unwrap().to_string();

    let language = json!({ "language": "en" });
    call("PATCH", "/me".into(), &u.ann, language, 200).await;

    let edition =
        json!({ "title": "Dune", "format": "physical", "authors": [{ "name": "F. H." }] });
    let edition = id(&call("POST", "/editions".into(), &u.ann, edition, 201).await);
    let length = json!({ "page_count": 400 });
    call(
        "POST",
        format!("/editions/{edition}/length"),
        &u.ann,
        length,
        200,
    )
    .await;

    let item = json!({ "edition_id": edition, "ownership": "owned" });
    let item = id(&call("POST", "/me/library/items".into(), &u.ann, item, 201).await);
    let items = format!("/me/library/items/{item}");
    call("PATCH", items.clone(), &u.ann, json!({ "rating": 5 }), 200).await;
    let authors = json!({ "authors": [{ "name": "Frank Herbert" }] });
    call(
        "PATCH",
        format!("/editions/{edition}"),
        &u.admin,
        authors,
        200,
    )
    .await;
    let tag = json!({ "name": "Desert", "is_spoiler": false, "color": "#c2a46d" });
    let tag = id(&call("POST", "/tags".into(), &u.admin, tag, 201).await);
    call(
        "PUT",
        format!("{items}/tags/{tag}"),
        &u.ann,
        Value::Null,
        200,
    )
    .await;
    call("GET", "/me/library/items".into(), &u.ann, Value::Null, 200).await;

    let reading = json!({ "started_on": "2026-01-01", "position": 10 });
    let reading = id(&call("POST", format!("{items}/readings"), &u.ann, reading, 201).await);
    let changes = json!({ "started_on": "2026-01-02" });
    call(
        "PATCH",
        format!("{items}/readings/{reading}"),
        &u.ann,
        changes,
        200,
    )
    .await;

    let loan = json!({ "name": "Zoe" });
    let loan = id(&call("POST", format!("{items}/loans"), &u.ann, loan, 201).await);
    let changes = json!({ "name": "Zoey" });
    call("PATCH", format!("/me/loans/{loan}"), &u.ann, changes, 200).await;
    call(
        "POST",
        format!("/me/loans/{loan}/return"),
        &u.ann,
        json!({}),
        200,
    )
    .await;

    let series = id(&call(
        "POST",
        "/series".into(),
        &u.ann,
        json!({ "name": "Dune" }),
        201,
    )
    .await);
    let place = json!({ "position": 1 });
    let path = format!("/editions/{edition}/series/{series}");
    call("PUT", path, &u.ann, place, 200).await;

    let shared = shared_edition(&u.pool, "9780140328721", "Matilda").await;
    let fix = json!({ "title": "Matilda!" });
    call("PATCH", format!("/editions/{shared}"), &u.admin, fix, 200).await;
    let loan = json!({ "edition_id": shared, "ownership": "owned" });
    let owned = id(&call("POST", "/me/library/items".into(), &u.ann, loan, 201).await);
    let bob = id(&call(
        "PATCH",
        "/me".into(),
        &u.bob,
        json!({ "display_name": "Bob" }),
        200,
    )
    .await);
    let loan = json!({ "borrower_id": bob });
    let path = format!("/me/library/items/{owned}/loans");
    let loan = id(&call("POST", path, &u.ann, loan, 201).await);
    let path = format!("/me/loans/{loan}/borrowed-item");
    call("POST", path, &u.bob, Value::Null, 201).await;

    let meeting = json!({
        "club_id": TEST_CLUB,
        "starts_at": "2030-01-01T18:00:00Z",
        "references": [{ "kind": "series", "id": series }],
    });
    let meeting = id(&call("POST", "/meetings".into(), &u.admin, meeting, 201).await);
    let meetings = format!("/meetings/{meeting}");
    let answer = json!({ "going": true });
    call("PUT", format!("{meetings}/answer"), &u.ann, answer, 200).await;
    call(
        "PATCH",
        meetings.clone(),
        &u.admin,
        json!({ "place": "Ici" }),
        200,
    )
    .await;
    call("GET", "/meetings".into(), &u.ann, Value::Null, 200).await;
    call(
        "POST",
        format!("{meetings}/cancel"),
        &u.admin,
        json!(null),
        200,
    )
    .await;

    let name = json!({ "display_name": "Lio" });
    call("PATCH", "/me".into(), &u.admin, name, 200).await;
    let post = id(&blog.draft("Un").await);
    let posts = format!("/admin/blog/posts/{post}");
    call(
        "PATCH",
        posts.clone(),
        &u.admin,
        json!({ "title": "Deux" }),
        200,
    )
    .await;
    call(
        "POST",
        format!("{posts}/publish"),
        &u.admin,
        Value::Null,
        200,
    )
    .await;
    let references = json!([{ "kind": "series", "id": series }]);
    call(
        "PUT",
        format!("{posts}/references"),
        &u.admin,
        references,
        200,
    )
    .await;
    call(
        "POST",
        format!("{posts}/unpublish"),
        &u.admin,
        Value::Null,
        200,
    )
    .await;

    let song = json!({ "name": "Waltz", "body": "La", "all_guilds": true, "guild_ids": [] });
    let songs = "/discord/songs".to_string();
    let song_id = id(&call("POST", songs.clone(), &u.admin, song.clone(), 201).await);
    let songs = format!("{songs}/{song_id}");
    call("PUT", songs.clone(), &u.admin, song, 200).await;
    call("DELETE", songs, &u.admin, Value::Null, 204).await;

    let trigger =
        json!({ "keywords": ["waltz"], "reply": "La", "all_guilds": true, "guild_ids": [] });
    let triggers = "/discord/triggers".to_string();
    let trigger_id = id(&call("POST", triggers.clone(), &u.admin, trigger.clone(), 201).await);
    let triggers = format!("{triggers}/{trigger_id}");
    call("PUT", triggers.clone(), &u.admin, trigger, 200).await;
    call("DELETE", triggers, &u.admin, Value::Null, 204).await;

    let random = json!({ "reply": "La", "all_guilds": true, "guild_ids": [] });
    let randoms = "/discord/random-replies".to_string();
    let random_id = id(&call("POST", randoms.clone(), &u.admin, random.clone(), 201).await);
    let randoms = format!("{randoms}/{random_id}");
    call("PUT", randoms.clone(), &u.admin, random, 200).await;
    call("DELETE", randoms, &u.admin, Value::Null, 204).await;

    let reply = json!({ "command": "cry", "reply": "La", "all_guilds": true, "guild_ids": [] });
    let replies = "/discord/command-replies".to_string();
    let reply_id = id(&call("POST", replies.clone(), &u.admin, reply.clone(), 201).await);
    call("GET", replies.clone(), &u.admin, Value::Null, 200).await;
    let replies = format!("{replies}/{reply_id}");
    call("PUT", replies.clone(), &u.admin, reply, 200).await;
    call("DELETE", replies, &u.admin, Value::Null, 204).await;

    let guild = "01936f7e-0000-7000-8000-000000000001";
    sqlx::query(
        "INSERT INTO guilds (id, discord_id, name, created_at, updated_at)
         VALUES ($1::uuid, 1, 'A club', now(), now())",
    )
    .bind(guild)
    .execute(&pool)
    .await
    .unwrap();
    let birthday =
        json!({ "name": "Plum", "month": 3, "day": 10, "body": "Cake", "guild_ids": [guild] });
    let kind = "/discord/birthdays".to_string();
    let entry = id(&call("POST", kind.clone(), &u.admin, birthday.clone(), 201).await);
    let one = format!("{kind}/{entry}");
    call("PUT", one.clone(), &u.admin, birthday, 200).await;
    call("DELETE", one, &u.admin, Value::Null, 204).await;

    let next_song = format!("/discord/guilds/{guild}/next-song");
    call("POST", next_song, &u.admin, Value::Null, 200).await;
    let silence = format!("/discord/guilds/{guild}/silence");
    call("DELETE", silence, &u.admin, Value::Null, 204).await;
}

/// Read back from a pool of the server's own making: the one `#[sqlx::test]`
/// supplies does not go through `connect_lazy`.
#[sqlx::test(migrations = false)]
async fn the_server_pool_sets_a_30_second_idle_transaction_timeout(pool: PgPool) {
    let url = pool.connect_options().to_url_lossy();
    let pool = shelf_api::db::connect_lazy(url.as_str(), 1).unwrap();
    let timeout: String = sqlx::query_scalar("SHOW idle_in_transaction_session_timeout")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(timeout, "30s");
}
