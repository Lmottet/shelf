//! Audio Editions found or made from a book of a User's Audible export, by its
//! ASIN.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const PATH: &str = "/editions/by-asin/B000000001";

fn book() -> Value {
    json!({
        "title": "The Salt Lantern",
        "authors": ["Mira Vale"],
        "duration_minutes": 700,
        "language": "eng",
        "series": [{ "name": "The Lantern Cycle", "position": "3" }, { "name": "Tides" }],
    })
}

async fn put(u: &Users, who: &str, path: &str, body: Value) -> (u16, Value) {
    api(&u.app, "PUT", path, Some(who), Some(body)).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_written_with_other_spaces_or_stops_is_the_same_one(pool: PgPool) {
    let u = users(pool).await;
    let body = |name: &str| json!({ "title": "T", "authors": [name] });

    let (_, first) = put(&u, &u.ann, PATH, body("J.K. Rowling")).await;
    let next = "/editions/by-asin/B000000002";
    let (_, second) = put(&u, &u.ann, next, body("J. K. Rowling")).await;

    assert_eq!(second["authors"], first["authors"], "{second}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_new_asin_makes_an_audio_edition_with_its_series(pool: PgPool) {
    let u = users(pool).await;

    let (status, ed) = put(&u, &u.ann, PATH, book()).await;

    assert_eq!(status, 201, "{ed}");
    assert_eq!(ed["title"], "The Salt Lantern");
    assert_eq!(author_names(&ed), json!(["Mira Vale"]));
    assert_eq!(ed["format"], "audio");
    // Not typed in, though no provider gave it.
    assert_eq!(ed["from_audible"], true);
    assert_eq!(ed["source"], "manual");
    assert_eq!(ed["duration_minutes"], 700);
    assert_eq!(ed["language"], "eng");
    assert_eq!(ed["series"][0]["name"], "The Lantern Cycle");
    assert_eq!(ed["series"][0]["position"], 3.0);
    assert_eq!(ed["series"][1]["name"], "Tides");
    assert_eq!(ed["series"][1]["position"], json!(null));

    let (status, got) = api(&u.app, "GET", PATH, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["id"], ed["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_known_asin_answers_its_edition_and_changes_nothing_curated(pool: PgPool) {
    let u = users(pool).await;
    let (_, first) = put(&u, &u.ann, PATH, book()).await;

    let other = json!({ "title": "Another title", "authors": ["Someone Else"] });
    let (status, again) = put(&u, &u.bob, PATH, other).await;

    assert_eq!(status, 200, "{again}");
    assert_eq!(again["id"], first["id"]);
    assert_eq!(again["title"], "The Salt Lantern");
    assert_eq!(author_names(&again), json!(["Mira Vale"]));
    assert_eq!(again["series"], first["series"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_author_and_a_series_of_the_same_name_are_reused(pool: PgPool) {
    let u = users(pool).await;
    let (_, first) = put(&u, &u.ann, PATH, book()).await;

    let next = json!({
        "title": "The Second Lantern",
        "authors": ["mira vale"],
        "series": [{ "name": "the lantern cycle", "position": "4" }],
    });
    let (status, second) = put(&u, &u.ann, "/editions/by-asin/B000000002", next).await;

    assert_eq!(status, 201, "{second}");
    assert_eq!(second["authors"][0]["id"], first["authors"][0]["id"]);
    assert_eq!(second["series"][0]["id"], first["series"][0]["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_accepted_audio_edition_takes_the_asin_and_the_missing_length(pool: PgPool) {
    let u = users(pool).await;
    let typed = json!({ "title": "The Salt Lantern", "format": "audio" });
    let (_, mine) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(typed)).await;
    let mut body = book();
    body["edition_id"] = mine["id"].clone();

    let (status, ed) = put(&u, &u.bob, PATH, body.clone()).await;

    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["id"], mine["id"]);
    assert_eq!(ed["duration_minutes"], 700);
    assert_eq!(ed["series"], json!([]), "only a new Edition gets Series");
    let (status, got) = api(&u.app, "GET", PATH, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["id"], mine["id"]);

    // Another marketplace's ASIN of the same book: the Edition keeps its first.
    let second = "/editions/by-asin/2000000000";
    let (status, ed) = put(&u, &u.bob, second, body).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["id"], mine["id"]);
    let (status, _) = api(&u.app, "GET", second, Some(&u.bob), None).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_an_audio_edition_can_be_accepted(pool: PgPool) {
    let u = users(pool).await;
    let typed = json!({ "title": "The Salt Lantern", "format": "physical" });
    let (_, paper) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(typed)).await;
    let mut body = book();

    body["edition_id"] = paper["id"].clone();
    let (status, answer) = put(&u, &u.ann, PATH, body.clone()).await;
    assert_eq!(status, 422, "{answer}");

    body["edition_id"] = json!("01900000-0000-7000-8000-000000000000");
    let (status, answer) = put(&u, &u.ann, PATH, body).await;
    assert_eq!(status, 404, "{answer}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn invalid_audible_input_is_a_422(pool: PgPool) {
    let u = users(pool).await;
    for path in ["/editions/by-asin/short", "/editions/by-asin/b000000001"] {
        let (status, body) = put(&u, &u.ann, path, book()).await;
        assert_eq!(status, 422, "{path} -> {body}");
    }
    let many: Vec<String> = (0..51).map(|n| format!("Author {n}")).collect();
    for bad in [
        json!({ "title": " " }),
        json!({ "title": "X", "authors": [""] }),
        json!({ "title": "X", "authors": many }),
        json!({ "title": "X", "language": "english" }),
        json!({ "title": "X", "duration_minutes": 0 }),
        json!({ "title": "X", "series": [{ "name": " " }] }),
        json!({ "title": "X", "series": vec![json!({ "name": "S" }); 11] }),
    ] {
        let (status, body) = put(&u, &u.ann, PATH, bad.clone()).await;
        assert_eq!(status, 422, "{bad} -> {body}");
    }
    let (status, _) = api(&u.app, "GET", PATH, Some(&u.ann), None).await;
    assert_eq!(status, 404, "a refusal writes nothing");
}
