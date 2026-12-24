//! ISBN lookup: `POST /editions/lookup`. Providers are played by a per-test
//! wiremock server; fixtures under tests/api/fixtures are captured real
//! responses (Open Library's from openlibrary.org on 2026-12-20, trimmed of
//! bulky fields, unless a test says otherwise; the real /isbn/{isbn}.json
//! answers 302 to /books/{key}.json). Google Books' are hand-written.

mod authors;
mod concurrency;
mod google_books;
mod open_library;
mod series;

use std::time::{Duration, Instant};

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{header_regex, method, path, path_regex, query_param},
};

const FOX: &str = "9780140328721";

/// Valid ISBN-13s for tests that need a new book per case.
const OTHER_ISBNS: [&str; 6] = [
    "9780306406157",
    "9780804429573",
    "9782070360024",
    "9782070612758",
    "9782253004226",
    "9782732487595",
];

/// What a provider might answer as a page count, and what Shelf keeps of it.
fn page_counts() -> [(Value, Value); 6] {
    [
        (json!(100_000), json!(100_000)),
        (json!(100_001), Value::Null),
        (json!(0), Value::Null),
        (json!(-5), Value::Null),
        (json!(96.5), Value::Null),
        (json!("96"), Value::Null),
    ]
}

async fn lookup(app: &TestApp, bearer: Option<&str>, isbn: &str) -> (u16, Value) {
    api(
        app,
        "POST",
        "/editions/lookup",
        bearer,
        Some(json!({ "isbn": isbn })),
    )
    .await
}

async fn provider_requests(app: &TestApp) -> usize {
    app.mock.received_requests().await.unwrap().len()
}

const EDITION_FIXTURE: &str =
    include_str!("../fixtures/open_library/edition_fantastic_mr_fox.json");

const AUTHOR_FIXTURE: &str = include_str!("../fixtures/open_library/author_roald_dahl.json");

const FOX_WORK_FIXTURE: &str = include_str!("../fixtures/open_library/work_fantastic_mr_fox.json");

fn json_response(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "application/json")
}

/// The happy Open Library: ISBN redirect, edition document, Work, author document.
async fn mount_fox(app: &TestApp) {
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .and(header_regex("user-agent", "test@example.com"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("location", "/openlibrary/books/OL7353617M.json"),
        )
        .mount(&app.mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/books/OL7353617M.json"))
        .respond_with(json_response(EDITION_FIXTURE))
        .mount(&app.mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/works/OL45804W.json"))
        .respond_with(json_response(FOX_WORK_FIXTURE))
        .mount(&app.mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL34184A.json"))
        .respond_with(json_response(AUTHOR_FIXTURE))
        .mount(&app.mock)
        .await;
}

async fn mount_isbn_status(app: &TestApp, isbn: &str, status: u16) {
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{isbn}.json")))
        .respond_with(ResponseTemplate::new(status).set_body_string("<html>nope</html>"))
        .mount(&app.mock)
        .await;
}

async fn requests_to(app: &TestApp, prefix: &str) -> usize {
    app.mock
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path().starts_with(prefix))
        .count()
}

async fn edition_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM editions")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn confirm(app: &TestApp, bearer: Option<&str>, isbn: &str) -> (u16, Value) {
    api(
        app,
        "POST",
        "/editions/lookup/confirm",
        bearer,
        Some(json!({ "isbn": isbn })),
    )
    .await
}

// Fixtures are hand-written from the documented volumes shape (no API key was
// available); see fixtures/google_books/README.md.

const GOOGLE_FIXTURE: &str = include_str!("../fixtures/google_books/volumes_fantastic_mr_fox.json");

const GOOGLE_EMPTY: &str = include_str!("../fixtures/google_books/volumes_empty.json");

fn google_response(body: &str, cache_control: &str) -> ResponseTemplate {
    json_response(body).insert_header("cache-control", cache_control)
}

async fn mount_google(app: &TestApp, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .and(query_param("q", format!("isbn:{FOX}")))
        .and(query_param("key", "test-books-key"))
        .respond_with(response)
        .mount(&app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookup_requires_login(pool: PgPool) {
    let w = users(pool).await;
    let (status, _) = lookup(&w.app, None, FOX).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn malformed_isbns_are_422_without_any_provider_call(pool: PgPool) {
    let w = users(pool).await;
    for bad in ["", "abc", "9780140328722", "0140328727", "9771234567003"] {
        let (status, body) = lookup(&w.app, Some(&w.ann), bad).await;
        assert_eq!(status, 422, "{bad:?} -> {body}");
        assert_eq!(body["code"], "validation");
    }
    assert_eq!(provider_requests(&w.app).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_shared_edition_answers_without_a_provider_call(pool: PgPool) {
    let w = users(pool.clone()).await;
    let id = shared_edition(&pool, FOX, "Already Known").await;
    // ISBN-10 input is converted before the lookup.
    let (status, body) = lookup(&w.app, Some(&w.ann), "0140328726").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["source"], "open_library");
    assert_eq!(body["edition"]["id"], id.to_string());
    assert_eq!(body["edition"]["title"], "Already Known");
    assert_eq!(provider_requests(&w.app).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_finds_their_own_manual_edition_but_not_anyone_elses(pool: PgPool) {
    let w = users(pool).await;
    let mine = json!({
        "title": "Ann's copy", "format": "physical", "isbn13": FOX,
        "authors": [{ "name": "Ann Author" }],
    });
    let (_, created) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(mine)).await;
    let cycle = json!({ "name": "Cycle" });
    let (_, series) = api(&w.app, "POST", "/series", Some(&w.ann), Some(cycle)).await;
    let at = format!(
        "/editions/{}/series/{}",
        created["id"].as_str().unwrap(),
        series["id"].as_str().unwrap()
    );
    let place = json!({ "position": 2.0 });
    let (status, placed) = api(&w.app, "PUT", &at, Some(&w.ann), Some(place)).await;
    assert_eq!(status, 200, "{placed}");

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["source"], "manual");
    assert_eq!(body["edition"]["id"], created["id"]);
    assert_eq!(body["edition"]["authors"][0]["name"], "Ann Author");
    assert_eq!(body["edition"]["series"], placed["series"]);
    assert_eq!(placed["series"][0]["series_id"], series["id"]);
    assert_eq!(provider_requests(&w.app).await, 0);

    // Bob's lookup of the same ISBN must reach the providers (and see nothing of Ann's).
    let (status, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_ne!(body["edition"]["id"], created["id"]);
    assert!(provider_requests(&w.app).await > 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookup_never_touches_the_library(pool: PgPool) {
    let w = users(pool).await;
    mount_fox(&w.app).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "found");

    let (status, items) = api(&w.app, "GET", "/me/library/items", Some(&w.ann), None).await;
    assert_eq!(status, 200, "{items}");
    assert_eq!(items, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookups_are_rate_limited_per_user(pool: PgPool) {
    let w = users(pool).await;
    let app = w.app.with_lookup_limit(2, Duration::from_secs(60));
    for _ in 0..2 {
        let (status, _) = lookup(&app, Some(&w.ann), "9780140328722").await; // 422, still counts
        assert_eq!(status, 422);
    }
    let res = api_raw(
        &app,
        "POST",
        "/editions/lookup",
        Some(&w.ann),
        Some(json!({"isbn": FOX})),
    )
    .await;
    assert_eq!(res.status(), 429);
    assert!(res.headers().contains_key("retry-after"));

    // Bob has his own allowance.
    let (status, _) = lookup(&app, Some(&w.bob), "9780140328722").await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_shared_edition_wins_over_the_users_own_manual_one(pool: PgPool) {
    let w = users(pool.clone()).await;
    let mine = json!({ "title": "Ann's copy", "format": "physical", "isbn13": FOX });
    let (status, _) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(mine)).await;
    assert_eq!(status, 201);
    let shared = shared_edition(&pool, FOX, "Shared").await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["edition"]["id"], shared.to_string(), "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_own_manual_edition_wins_over_a_remembered_miss(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found");

    let mine = json!({ "title": "Ann's copy", "format": "physical", "isbn13": FOX });
    let (_, created) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(mine)).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "found", "{body}");
    assert_eq!(body["edition"]["id"], created["id"]);
    // The miss still stands for everyone else.
    let (_, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(body["status"], "not_found");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_user_gets_thirty_lookups_before_being_limited(pool: PgPool) {
    let w = users(pool).await;
    // A malformed ISBN still spends a lookup and reaches no provider.
    for n in 1..=30 {
        let (status, _) = lookup(&w.app, Some(&w.ann), "nope").await;
        assert_eq!(status, 422, "lookup {n}");
    }
    let (status, body) = lookup(&w.app, Some(&w.ann), "nope").await;
    assert_eq!(status, 429, "{body}");
}

/// 499 characters, a space, then more: cut at 500, without the space left over.
fn long_title() -> (String, String) {
    let kept = "é".repeat(499);
    (format!("{kept} and the rest"), kept)
}
