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

// ---- GET /authors ------------------------------------------------------------

/// The names suggested for `q`, percent-encoded as a client sends it.
async fn suggested(u: &Users, q: &str) -> Value {
    let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let (status, found) = api(
        &u.app,
        "GET",
        &format!("/authors?q={q}"),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(status, 200, "{found}");
    found
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].clone())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn typing_a_name_suggests_authors_prefix_matches_first(pool: PgPool) {
    let u = users(pool).await;
    let ed = manual(&u, &["Zoé Martin", "Anne Zoe", "Émile Zola", "Victor Hugo"]).await;

    let zo = json!(["Zoé Martin", "Anne Zoe", "Émile Zola"]);
    assert_eq!(suggested(&u, "zo").await, zo);
    assert_eq!(suggested(&u, "  ZÓ ").await, zo);
    assert_eq!(suggested(&u, "emile  zo").await, json!(["Émile Zola"]));
    assert_eq!(suggested(&u, "nobody").await, json!([]));
    // Not patterns: they match themselves only.
    assert_eq!(suggested(&u, "%").await, json!([]));
    assert_eq!(suggested(&u, "_").await, json!([]));

    // Another User's manual Edition shows nothing but the name they share.
    let (_, found) = api(&u.app, "GET", "/authors?q=hugo", Some(&u.bob), None).await;
    assert_eq!(found, json!([ed["authors"][3]]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_twenty_authors_are_suggested(pool: PgPool) {
    let u = users(pool).await;
    let names: Vec<String> = (0..21).map(|n| format!("Writer {n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    manual(&u, &names).await;
    assert_eq!(suggested(&u, "writer").await, json!(names[..20]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_blank_query_is_refused_and_signing_in_is_required(pool: PgPool) {
    let u = users(pool).await;
    for q in ["", "%20%09%C2%A0"] {
        let path = format!("/authors?q={q}");
        let (status, body) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(
            (status, &body["code"]),
            (422, &json!("validation")),
            "{body}"
        );
    }
    let (status, _) = api(&u.app, "GET", "/authors", Some(&u.ann), None).await;
    assert_eq!(status, 400);
    let (status, _) = api(&u.app, "GET", "/authors?q=a", None, None).await;
    assert_eq!(status, 401);
}

// ---- GET /authors/{id} -------------------------------------------------------

/// A manual Edition by "Kept Writer".
async fn by_kept_writer(u: &Users, bearer: &str, title: &str, year: Option<i32>) -> Value {
    let body = json!({ "title": title, "format": "ebook", "publication_year": year,
        "authors": ["Kept Writer"], "isbn13": "9780306406157" });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    ed
}

/// A shared Edition by "Kept Writer".
async fn shared_by_kept_writer(u: &Users, isbn13: &str, title: &str, year: i32) -> Value {
    let id = shared_edition(&u.pool, isbn13, title).await;
    let body = json!({ "authors": ["Kept Writer"], "publication_year": year });
    let path = format!("/editions/{id}");
    let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{ed}");
    ed
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_page_lists_shared_and_own_manual_editions_by_year_then_title(pool: PgPool) {
    let u = users(pool).await;
    let undated = by_kept_writer(&u, &u.ann, "Aardvark", None).await;
    let late = shared_by_kept_writer(&u, "9780140328721", "A", 2001).await;
    let second = shared_by_kept_writer(&u, "9782070360024", "zebra", 1990).await;
    let first = by_kept_writer(&u, &u.ann, "Étude", Some(1990)).await;
    let bobs = by_kept_writer(&u, &u.bob, "Hidden", Some(1980)).await;
    let author = &first["authors"][0];
    let path = format!("/authors/{}", id_of(author));
    let page = async |bearer: &str| {
        let (status, page) = api(&u.app, "GET", &path, Some(bearer), None).await;
        assert_eq!(status, 200, "{page}");
        page
    };

    let anns = page(&u.ann).await;
    assert_eq!(
        anns,
        json!({
            "id": author["id"], "name": "Kept Writer",
            "ol_author_id": null, "wikidata_id": null,
            "editions": [first, second, late, undated],
        })
    );
    assert_eq!(page(&u.bob).await["editions"], json!([bobs, second, late]));
    assert_eq!(page(&u.admin).await["editions"], json!([second, late]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_page_shows_the_ids_shelf_knows(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, 'Lonely Writer', 'OL23919A', 'Q34660', now(), now())",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let path = format!("/authors/{id}");
    let (status, page) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["ol_author_id"], "OL23919A");
    assert_eq!(page["wikidata_id"], "Q34660");
    assert_eq!(page["editions"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_author_is_not_found_and_signing_in_is_required(pool: PgPool) {
    let u = users(pool).await;
    let path = format!("/authors/{}", Uuid::now_v7());
    let (status, body) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(
        (status, &body["code"]),
        (404, &json!("not_found")),
        "{body}"
    );
    let (status, _) = api(&u.app, "GET", &path, None, None).await;
    assert_eq!(status, 401);
}
