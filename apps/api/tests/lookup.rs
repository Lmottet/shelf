//! ISBN lookup: `POST /editions/lookup`. Providers are played by a per-test
//! wiremock server; fixtures under tests/fixtures are captured real responses.

mod support;

use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;

const FOX: &str = "9780140328721";

struct World {
    app: TestApp,
    ann: String,
    bob: String,
}

async fn world(pool: PgPool) -> World {
    let app = TestApp::new(pool).await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let bob = bearer_for(&app, "sub-bob", "bob@example.com", "member").await;
    World { app, ann, bob }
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

// ---- no provider involved ---------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookup_requires_login(pool: PgPool) {
    let w = world(pool).await;
    let (status, _) = lookup(&w.app, None, FOX).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn malformed_isbns_are_422_without_any_provider_call(pool: PgPool) {
    let w = world(pool).await;
    for bad in ["", "abc", "9780140328722", "0140328727", "9771234567003"] {
        let (status, body) = lookup(&w.app, Some(&w.ann), bad).await;
        assert_eq!(status, 422, "{bad:?} -> {body}");
        assert_eq!(body["code"], "validation");
    }
    assert_eq!(provider_requests(&w.app).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_shared_edition_answers_without_a_provider_call(pool: PgPool) {
    let w = world(pool.clone()).await;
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
    let w = world(pool).await;
    let mine = json!({ "title": "Ann's copy", "format": "physical", "isbn13": FOX });
    let (_, created) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(mine)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["source"], "manual");
    assert_eq!(body["edition"]["id"], created["id"]);
    assert_eq!(provider_requests(&w.app).await, 0);

    // Bob's lookup of the same ISBN must reach the providers (and see nothing of Ann's).
    let (status, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_ne!(body["edition"]["id"], created["id"]);
    assert!(provider_requests(&w.app).await > 0);
}

// ---- Open Library -----------------------------------------------------------
// Fixtures captured from openlibrary.org on 2026-12-20 (trimmed of bulky
// fields). The real /isbn/{isbn}.json answers 302 to /books/{key}.json.

use std::time::{Duration, Instant};
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{header_regex, method, path, query_param},
};

const EDITION_FIXTURE: &str = include_str!("fixtures/open_library/edition_fantastic_mr_fox.json");
const AUTHOR_FIXTURE: &str = include_str!("fixtures/open_library/author_roald_dahl.json");

fn json_response(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), "application/json")
}

/// The happy Open Library: ISBN redirect, edition document, author document.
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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_hit_is_saved_as_a_shared_edition_and_reused(pool: PgPool) {
    let w = world(pool.clone()).await;
    mount_fox(&w.app).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["source"], "open_library");
    let ed = &body["edition"];
    assert_eq!(ed["title"], "Fantastic Mr. Fox");
    assert_eq!(ed["authors"], json!(["Roald Dahl"]));
    assert_eq!(ed["publication_year"], 1988);
    assert_eq!(ed["language"], "eng");
    assert_eq!(
        ed["cover_url"],
        "https://covers.openlibrary.org/b/id/15152634-L.jpg"
    );
    assert_eq!(ed["format"], "physical");
    assert_eq!(ed["isbn13"], FOX);
    assert_eq!(ed["is_manual"], false);
    assert!(ed["fetched_at"].is_string());
    let calls = requests_to(&w.app, "/openlibrary").await;

    // Another User's scan is answered from the shared Edition: same id, no provider call.
    let (status, again) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["edition"]["id"], ed["id"]);
    assert_eq!(requests_to(&w.app, "/openlibrary").await, calls);

    // And the saved Edition is fetchable like any shared one.
    let path = format!("/editions/{}", ed["id"].as_str().unwrap());
    let (status, got) = api(&w.app, "GET", &path, Some(&w.bob), None).await;
    assert_eq!(status, 200);
    assert_eq!(got["source"], "open_library");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failed_author_fetch_still_saves_the_edition(pool: PgPool) {
    let w = world(pool).await;
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(EDITION_FIXTURE))
        .mount(&w.app.mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL34184A.json"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&w.app.mock)
        .await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["edition"]["title"], "Fantastic Mr. Fox");
    assert_eq!(body["edition"]["authors"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_miss_is_cached_for_seven_days_unless_bypassed(pool: PgPool) {
    let w = world(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("not_found")),
        "{body}"
    );
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 1);

    // Anyone's repeat scan is answered from the miss table.
    let (_, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(body["status"], "not_found");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 1);

    // "Try again" bypasses it.
    let retry = json!({ "isbn": FOX, "bypass_miss_cache": true });
    let (_, body) = api(
        &w.app,
        "POST",
        "/editions/lookup",
        Some(&w.ann),
        Some(retry),
    )
    .await;
    assert_eq!(body["status"], "not_found");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 2);

    // After 7 days the miss has expired by itself.
    w.app
        .clock
        .advance(time::Duration::days(7) + time::Duration::minutes(1));
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bypassed_miss_that_now_hits_is_found_and_forgotten(pool: PgPool) {
    let w = world(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found");

    w.app.mock.reset().await;
    mount_fox(&w.app).await;
    let retry = json!({ "isbn": FOX, "bypass_miss_cache": true });
    let (_, body) = api(
        &w.app,
        "POST",
        "/editions/lookup",
        Some(&w.ann),
        Some(retry),
    )
    .await;
    assert_eq!(body["status"], "found", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_provider_failure_is_unavailable_not_a_500_and_not_cached(pool: PgPool) {
    let w = world(pool).await;
    mount_isbn_status(&w.app, FOX, 500).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("unavailable")),
        "{body}"
    );
    // One retry on 5xx.
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 2);

    // Not remembered as a miss: the next scan asks again.
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "unavailable");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 4);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_5xx_followed_by_success_is_retried_once(pool: PgPool) {
    let w = world(pool).await;
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&w.app.mock)
        .await;
    mount_fox(&w.app).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "found", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_4xx_other_than_404_is_not_retried(pool: PgPool) {
    let w = world(pool).await;
    mount_isbn_status(&w.app, FOX, 403).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "unavailable");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_slow_provider_is_unavailable_within_the_deadline(pool: PgPool) {
    let w = world(pool).await;
    Mock::given(method("GET"))
        .respond_with(json_response(EDITION_FIXTURE).set_delay(Duration::from_secs(3)))
        .mount(&w.app.mock)
        .await;

    let started = Instant::now();
    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("unavailable")),
        "{body}"
    );
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "{:?}",
        started.elapsed()
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn two_simultaneous_scans_of_a_new_isbn_share_one_edition(pool: PgPool) {
    let w = world(pool).await;
    mount_fox(&w.app).await;

    let ((s1, a), (s2, b)) = tokio::join!(
        lookup(&w.app, Some(&w.ann), FOX),
        lookup(&w.app, Some(&w.bob), FOX),
    );
    assert_eq!((s1, s2), (200, 200), "{a} {b}");
    assert_eq!(a["status"], "found");
    assert_eq!(b["status"], "found");
    assert_eq!(a["edition"]["id"], b["edition"]["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookup_never_touches_the_library(pool: PgPool) {
    let w = world(pool).await;
    mount_fox(&w.app).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "found");

    let (status, items) = api(&w.app, "GET", "/me/library/items", Some(&w.ann), None).await;
    assert_eq!(status, 200, "{items}");
    assert_eq!(
        items
            .as_array()
            .map(Vec::len)
            .or_else(|| items["items"].as_array().map(Vec::len)),
        Some(0),
        "{items}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn lookups_are_rate_limited_per_user(pool: PgPool) {
    let w = world(pool).await;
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

// ---- Google Books fallback --------------------------------------------------
// Fixtures are hand-written from the documented volumes shape (no API key was
// available); see fixtures/google_books/README.md.

const GOOGLE_FIXTURE: &str = include_str!("fixtures/google_books/volumes_fantastic_mr_fox.json");
const GOOGLE_EMPTY: &str = include_str!("fixtures/google_books/volumes_empty.json");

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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_google_hit_is_shown_as_a_candidate_and_not_saved(pool: PgPool) {
    let w = world(pool.clone()).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "public, max-age=3600")).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "candidate", "{body}");
    let c = &body["candidate"];
    assert_eq!(c["source"], "google");
    assert_eq!(c["isbn13"], FOX);
    assert_eq!(c["title"], "Fantastic Mr Fox");
    assert_eq!(c["authors"], json!(["Roald Dahl"]));
    assert_eq!(c["publication_year"], 2007);
    assert_eq!(c["language"], "eng");
    assert_eq!(c["format"], "physical");
    assert!(
        c["cover_url"]
            .as_str()
            .unwrap()
            .starts_with("https://books.google.com/books/content?id=HAND_WRITTEN_VOLUME_ID"),
        "{c}"
    );
    assert_eq!(edition_count(&pool).await, 0, "a Google hit must not be persisted");
}
