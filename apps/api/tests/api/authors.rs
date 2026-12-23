//! Authors: shared by every Edition that lists them, matched by name.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Ann's manual Edition listing these Authors.
async fn manual(u: &Users, authors: &[&str]) -> Value {
    let body = json!({ "title": "T", "format": "ebook", "authors": authors });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    ed
}

fn id_of(value: &Value) -> Uuid {
    value["id"].as_str().unwrap().parse().unwrap()
}

async fn author_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM authors")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_lists_its_authors_in_order_each_once(pool: PgPool) {
    let u = users(pool.clone()).await;
    let ed = manual(&u, &["  Zoé Second ", "Adam First", "ZOE SECOND"]).await;
    assert_eq!(author_names(&ed), json!(["Zoé Second", "Adam First"]));
    assert_eq!(id_of(&ed["authors"][0]).get_version_num(), 7);
    assert_eq!(
        mirrored_authors(&pool, id_of(&ed)).await,
        ["Zoé Second", "Adam First"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_name_finds_its_author_whatever_the_case_accents_or_spaces(pool: PgPool) {
    let u = users(pool.clone()).await;
    let first = manual(&u, &["Christelle Dabos", "Jürgen Weiß"]).await;
    let again = manual(&u, &["\u{a0}CHRISTELLE \u{2003} dabos\n", "jurgen weiss"]).await;
    assert_eq!(again["authors"], first["authors"]);
    // The Author keeps the name they were created with, on both.
    assert_eq!(
        mirrored_authors(&pool, id_of(&again)).await,
        ["Christelle Dabos", "Jürgen Weiß"]
    );
    assert_eq!(author_count(&pool).await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn new_names_written_at_once_make_one_author(pool: PgPool) {
    let u = users(pool.clone()).await;
    let all = (0..5).map(|_| manual(&u, &["New Writer"]));
    futures_util::future::join_all(all).await;
    assert_eq!(author_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_correction_replaces_clears_or_keeps_the_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let known = manual(&u, &["Known Writer"]).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}");
    let correct = async |body: Value| {
        let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
        assert_eq!(status, 200, "{ed}");
        ed
    };

    let ed = correct(json!({ "authors": ["New Writer", "known writer"] })).await;
    assert_eq!(author_names(&ed), json!(["New Writer", "Known Writer"]));
    assert_eq!(ed["authors"][1], known["authors"][0]);
    assert_eq!(
        mirrored_authors(&pool, shared).await,
        ["New Writer", "Known Writer"]
    );

    let kept = correct(json!({ "title": "Other" })).await;
    assert_eq!(kept["authors"], ed["authors"]);

    let cleared = correct(json!({ "authors": [] })).await;
    assert_eq!(cleared["authors"], json!([]));
    assert_eq!(mirrored_authors(&pool, shared).await, Vec::<String>::new());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_read_of_an_edition_carries_its_authors(pool: PgPool) {
    let u = users(pool).await;
    let ed = manual(&u, &["One", "Two"]).await;
    let authors = &ed["authors"];
    let item = json!({ "edition_id": ed["id"], "ownership": "owned" });
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(item),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    assert_eq!(item["edition"]["authors"], *authors);

    let path = format!("/editions/{}", id_of(&ed));
    let (_, got) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(got["authors"], *authors);
    let (_, own) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(own[0]["edition"]["authors"], *authors, "{own}");

    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let visible = json!({ "visibility": "visible" });
    api(&u.app, "PATCH", "/me/library", Some(&u.ann), Some(visible)).await;
    let path = format!("/libraries/{}", id_of(&library));
    let (_, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(view["items"][0]["edition"]["authors"], *authors, "{view}");
}

/// Editions written before Authors existed get theirs from their strings,
/// which stay as they were for the previous release.
#[sqlx::test(migrations = false)]
async fn the_migration_turns_author_strings_into_shared_authors(pool: PgPool) {
    migrations::before(&pool, "authors").await;
    let seed = async |title: &str, days_ago: i32, authors: &[&str]| -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO editions (id, title, authors, source, created_at)
             VALUES ($1, $2, $3, 'open_library', now() - make_interval(days => $4))",
        )
        .bind(id)
        .bind(title)
        .bind(authors)
        .bind(days_ago)
        .execute(&pool)
        .await
        .unwrap();
        id
    };
    let older = seed("A", 2, &["\u{a0}Christelle Dabos ", "Victor Hugo"]).await;
    let newer = seed("B", 1, &["VICTOR HÜGO", "christelle  dabos", "Victor Hugo"]).await;
    let none = seed("C", 0, &[]).await;
    let blank = seed("D", 0, &["\t", "Last"]).await;
    migrations::rest(&pool).await;

    let links: Vec<(Uuid, i32, String, Uuid)> = sqlx::query_as(
        "SELECT l.edition_id, l.position, a.name, a.id
         FROM edition_authors l JOIN authors a ON a.id = l.author_id
         JOIN editions e ON e.id = l.edition_id
         ORDER BY e.created_at, l.position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let listed: Vec<(Uuid, i32, &str)> = links
        .iter()
        .map(|(e, p, n, _)| (*e, *p, n.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (older, 1, "Christelle Dabos"),
            (older, 2, "Victor Hugo"),
            (newer, 1, "Victor Hugo"),
            (newer, 2, "Christelle Dabos"),
            (blank, 1, "Last"),
        ]
    );
    assert!(links.iter().all(|(.., a)| a.get_version_num() == 7));
    assert_eq!(author_count(&pool).await, 3);
    assert_eq!(mirrored_authors(&pool, none).await, Vec::<String>::new());
    assert_eq!(
        mirrored_authors(&pool, newer).await,
        ["VICTOR HÜGO", "christelle  dabos", "Victor Hugo"]
    );
}
