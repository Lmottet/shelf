//! ISBN lookup: `POST /editions/lookup`. Providers are played by a per-test
//! wiremock server; fixtures under tests/api/fixtures are captured real responses.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const FOX: &str = "9780140328721";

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
    matchers::{header_regex, method, path, path_regex, query_param},
};

const EDITION_FIXTURE: &str = include_str!("fixtures/open_library/edition_fantastic_mr_fox.json");
const AUTHOR_FIXTURE: &str = include_str!("fixtures/open_library/author_roald_dahl.json");
const FOX_WORK_FIXTURE: &str = include_str!("fixtures/open_library/work_fantastic_mr_fox.json");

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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_hit_is_saved_as_a_shared_edition_and_reused(pool: PgPool) {
    let w = users(pool.clone()).await;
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
    let w = users(pool).await;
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

// ---- authors come from the Work (#81) ---------------------------------------
// The French "A Court of Thorns and Roses": its edition record lists two
// unrelated people next to Sarah J. Maas; its Work lists only her. Captured
// from openlibrary.org on 2026-12-21.

const PALAIS: &str = "9782732487595";
const PALAIS_FIXTURE: &str = include_str!("fixtures/open_library/edition_un_palais_d_epines.json");
const ACOTAR_WORK_FIXTURE: &str =
    include_str!("fixtures/open_library/work_a_court_of_thorns_and_roses.json");
const MAAS_FIXTURE: &str = include_str!("fixtures/open_library/author_sarah_j_maas.json");

/// The edition record and its three authors; the Work is mounted by each test.
async fn mount_palais_edition(app: &TestApp) {
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{PALAIS}.json")))
        .respond_with(json_response(PALAIS_FIXTURE))
        .mount(&app.mock)
        .await;
    for (id, body) in [
        ("OL7115219A", MAAS_FIXTURE.to_string()),
        (
            "OL6884154A",
            json!({ "name": "Lindsey Leavitt" }).to_string(),
        ),
        ("OL7007818A", json!({ "name": "Robin Mellom" }).to_string()),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/openlibrary/authors/{id}.json")))
            .respond_with(json_response(&body))
            .mount(&app.mock)
            .await;
    }
}

async fn mount_acotar_work(app: &TestApp, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/openlibrary/works/OL17352669W.json"))
        .respond_with(response)
        .mount(&app.mock)
        .await;
}

const EDITION_AUTHORS: [&str; 3] = ["Sarah J. Maas", "Lindsey Leavitt", "Robin Mellom"];

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_editions_authors_come_from_its_work(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["edition"]["title"], "Un palais d'épines et de roses");
    assert_eq!(body["edition"]["authors"], json!(["Sarah J. Maas"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failing_work_falls_back_to_the_edition_records_authors(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, ResponseTemplate::new(500)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["edition"]["authors"], json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_work_too_slow_for_the_provider_timeout_falls_back(pool: PgPool) {
    let mut w = users(pool).await;
    w.app = w
        .app
        .with_lookup_deadline(Duration::from_secs(3))
        .with_provider_timeout(Duration::from_millis(300));
    mount_palais_edition(&w.app).await;
    let slow = json_response(ACOTAR_WORK_FIXTURE).set_delay(Duration::from_secs(30));
    mount_acotar_work(&w.app, slow).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["edition"]["authors"], json!(EDITION_AUTHORS));
}

/// Looks up the Palais against a Work with this body and returns its authors.
async fn authors_with_work(pool: PgPool, work: Value) -> Value {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(&work.to_string())).await;
    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    body["edition"]["authors"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_work_with_no_authors_falls_back_to_the_edition_records_authors(pool: PgPool) {
    let work = json!({ "title": "A Court of Thorns and Roses", "authors": [] });
    assert_eq!(authors_with_work(pool, work).await, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_work_without_an_authors_field_falls_back_too(pool: PgPool) {
    let work = json!({ "title": "A Court of Thorns and Roses" });
    assert_eq!(authors_with_work(pool, work).await, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_work_naming_only_unusable_author_keys_falls_back_too(pool: PgPool) {
    let work = json!({ "authors": [{ "author": { "key": "/people/someone" } }] });
    assert_eq!(authors_with_work(pool, work).await, json!(EDITION_AUTHORS));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_without_a_work_keeps_its_own_authors(pool: PgPool) {
    let w = users(pool).await;
    let mut edition: Value = serde_json::from_str(PALAIS_FIXTURE).unwrap();
    edition.as_object_mut().unwrap().remove("works");
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{PALAIS}.json")))
        .respond_with(json_response(&edition.to_string()))
        .with_priority(1)
        .mount(&w.app.mock)
        .await;
    mount_palais_edition(&w.app).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["edition"]["authors"], json!(EDITION_AUTHORS));
    assert_eq!(requests_to(&w.app, "/openlibrary/works").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_retry_does_not_ask_for_the_work_again(pool: PgPool) {
    // The first scan gets the Work but runs out of time on an author; the
    // retry finds the Work held and asks only for what is missing.
    let mut u = users(pool).await;
    u.app = u.app.with_lookup_deadline(Duration::from_secs(3));
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL34184A.json"))
        .respond_with(json_response(AUTHOR_FIXTURE).set_delay(Duration::from_secs(30)))
        .up_to_n_times(1)
        .mount(&u.app.mock)
        .await;
    mount_fox(&u.app).await;

    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "unavailable");
    assert_eq!(requests_to(&u.app, "/openlibrary/works").await, 1);

    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "found", "{body}");
    assert_eq!(body["edition"]["authors"], json!(["Roald Dahl"]));
    assert_eq!(requests_to(&u.app, "/openlibrary/works").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_miss_is_cached_for_seven_days_unless_bypassed(pool: PgPool) {
    let w = users(pool).await;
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
    let w = users(pool).await;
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
    let w = users(pool).await;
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
    let w = users(pool).await;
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
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 403).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "unavailable");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_slow_provider_is_unavailable_within_the_deadline(pool: PgPool) {
    let w = users(pool).await;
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
    let w = users(pool).await;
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
    let w = users(pool).await;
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
    let w = users(pool.clone()).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(
        &w.app,
        google_response(GOOGLE_FIXTURE, "public, max-age=3600"),
    )
    .await;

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
    assert_eq!(
        edition_count(&pool).await,
        0,
        "a Google hit must not be persisted"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn google_is_not_asked_when_open_library_hits(pool: PgPool) {
    let w = users(pool).await;
    mount_fox(&w.app).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "found");
    assert_eq!(requests_to(&w.app, "/books/").await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn both_providers_missing_records_the_miss(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(
        &w.app,
        google_response(GOOGLE_EMPTY, "public, max-age=3600"),
    )
    .await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("not_found")),
        "{body}"
    );
    assert_eq!(requests_to(&w.app, "/books/").await, 1);

    // The miss table answers the next scan without asking either provider.
    let (_, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(body["status"], "not_found");
    assert_eq!(requests_to(&w.app, "/books/").await, 1);
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_volume_for_another_isbn_is_not_a_hit(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    let other = GOOGLE_FIXTURE.replace("9780140328721", "9780140328738");
    mount_google(&w.app, google_response(&other, "max-age=60")).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_provider_failing_without_a_hit_is_unavailable_and_not_a_miss(pool: PgPool) {
    let w = users(pool).await;
    // Open Library down, Google has nothing.
    mount_isbn_status(&w.app, FOX, 500).await;
    mount_google(&w.app, google_response(GOOGLE_EMPTY, "max-age=60")).await;
    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("unavailable")),
        "{body}"
    );

    // Google down, Open Library has nothing.
    w.app.mock.reset().await;
    mount_isbn_status(&w.app, FOX, 404).await;
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&w.app.mock)
        .await;
    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        (status, &body["status"]),
        (200, &json!("unavailable")),
        "{body}"
    );

    // Neither failure was remembered as a miss.
    w.app.mock.reset().await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=60")).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_google_hit_is_held_briefly_and_answers_repeat_scans(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=3600")).await;

    let (_, first) = lookup(&w.app, Some(&w.ann), FOX).await;
    let (_, second) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(first["status"], "candidate");
    assert_eq!(second["candidate"], first["candidate"]);
    assert_eq!(requests_to(&w.app, "/books/").await, 1);

    // The hold is capped at 10 minutes even though Google allowed an hour.
    w.app.clock.advance(time::Duration::minutes(11));
    let (_, third) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(third["status"], "candidate");
    assert_eq!(requests_to(&w.app, "/books/").await, 2);
}

// ---- confirming a Google candidate -------------------------------------------

/// Ann scans FOX; Open Library misses and Google answers.
async fn scan_google_hit(w: &Users, cache_control: &str) {
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, cache_control)).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirm_requires_login(pool: PgPool) {
    let w = users(pool).await;
    let (status, _) = confirm(&w.app, None, FOX).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_saves_the_cached_candidate_as_a_shared_google_edition(pool: PgPool) {
    let w = users(pool.clone()).await;
    scan_google_hit(&w, "max-age=3600").await;
    let calls = requests_to(&w.app, "/books/").await;

    let (status, ed) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["source"], "google");
    assert_eq!(ed["isbn13"], FOX);
    assert_eq!(ed["title"], "Fantastic Mr Fox");
    assert_eq!(ed["is_manual"], false);
    assert!(ed["fetched_at"].is_string());
    assert!(
        ed["cover_url"]
            .as_str()
            .unwrap()
            .starts_with("https://books.google.com/"),
        "{ed}"
    );
    // Served from the held copy: Google was not asked again.
    assert_eq!(requests_to(&w.app, "/books/").await, calls);
    let created_by: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT created_by FROM editions WHERE isbn13 = $1")
            .bind(FOX)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(created_by, None);

    // From now on everyone's lookup is answered by the saved Edition.
    let (_, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(body["status"], "found");
    assert_eq!(body["source"], "google");
    assert_eq!(body["edition"]["id"], ed["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_after_the_hold_expired_asks_google_again(pool: PgPool) {
    let w = users(pool).await;
    scan_google_hit(&w, "max-age=60").await;
    w.app.clock.advance(time::Duration::minutes(2));

    let (status, ed) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["source"], "google");
    assert_eq!(requests_to(&w.app, "/books/").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_after_expiry_when_google_no_longer_has_it_is_404(pool: PgPool) {
    let w = users(pool.clone()).await;
    scan_google_hit(&w, "max-age=60").await;
    w.app.clock.advance(time::Duration::minutes(2));
    w.app.mock.reset().await;
    mount_google(&w.app, google_response(GOOGLE_EMPTY, "max-age=60")).await;

    let (status, body) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(edition_count(&pool).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_after_expiry_when_google_is_down_is_502_not_500(pool: PgPool) {
    let w = users(pool.clone()).await;
    scan_google_hit(&w, "max-age=60").await;
    w.app.clock.advance(time::Duration::minutes(2));
    w.app.mock.reset().await;
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&w.app.mock)
        .await;

    let (status, body) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 502, "{body}");
    assert_eq!(body["code"], "upstream");
    assert_eq!(edition_count(&pool).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_never_takes_fields_from_the_client(pool: PgPool) {
    let w = users(pool.clone()).await;
    scan_google_hit(&w, "max-age=3600").await;

    let forged =
        json!({ "isbn": FOX, "title": "Forged", "cover_url": "https://evil.example/x.jpg" });
    let (status, body) = api(
        &w.app,
        "POST",
        "/editions/lookup/confirm",
        Some(&w.ann),
        Some(forged),
    )
    .await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(edition_count(&pool).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_an_isbn_with_a_malformed_value_is_422_without_a_provider_call(pool: PgPool) {
    let w = users(pool).await;
    let (status, _) = confirm(&w.app, Some(&w.ann), "9780140328722").await;
    assert_eq!(status, 422);
    assert_eq!(provider_requests(&w.app).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_existing_shared_edition_wins_over_a_confirm(pool: PgPool) {
    let w = users(pool.clone()).await;
    scan_google_hit(&w, "max-age=3600").await;
    // An Admin-corrected Edition appears meanwhile (another scan, an import).
    let id = shared_edition(&pool, FOX, "Corrected Title").await;
    sqlx::query("UPDATE editions SET admin_locked = true WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    let (status, ed) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["id"], id.to_string());
    assert_eq!(ed["title"], "Corrected Title");
    assert_eq!(ed["admin_locked"], true);
    assert_eq!(edition_count(&pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn confirming_is_independent_of_another_users_manual_edition(pool: PgPool) {
    let w = users(pool.clone()).await;
    let mine = json!({ "title": "Ann's copy", "format": "physical", "isbn13": FOX });
    let (_, manual) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(mine)).await;
    // Bob scans and confirms; Ann's private Edition is neither used nor touched.
    scan_google_as(&w, &w.bob).await;
    let (status, ed) = confirm(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(status, 200, "{ed}");
    assert_ne!(ed["id"], manual["id"]);
    assert_eq!(ed["is_manual"], false);
    assert_eq!(edition_count(&pool).await, 2);
    // Confirming adds nothing to anyone's Library.
    let (_, items) = api(&w.app, "GET", "/me/library/items", Some(&w.bob), None).await;
    assert_eq!(
        items
            .as_array()
            .map(Vec::len)
            .or_else(|| items["items"].as_array().map(Vec::len)),
        Some(0),
        "{items}"
    );
}

async fn scan_google_as(w: &Users, bearer: &str) {
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=3600")).await;
    let (_, body) = lookup(&w.app, Some(bearer), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
}

// ---- many scans at once -------------------------------------------------------

/// The `n`th of a run of valid ISBN-13s.
fn nth_isbn(n: usize) -> String {
    let body = format!("97800000{n:04}");
    let sum: u32 = body
        .bytes()
        .enumerate()
        .map(|(i, d)| u32::from(d - b'0') * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    format!("{body}{}", (10 - sum % 10) % 10)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_burst_of_scans_makes_progress_and_does_not_block_the_next_one(pool: PgPool) {
    // Room for about 20 outbound calls per deadline; each book needs three.
    let app = TestApp::with_env(
        pool,
        &[
            ("PROVIDER_MIN_INTERVAL_MS", "50"),
            ("ISBN_LOOKUP_DEADLINE_MS", "1000"),
        ],
    )
    .await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    Mock::given(method("GET"))
        .and(path_regex("^/openlibrary/isbn/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "title": "Book",
            "authors": [{"key": "/authors/OL1A"}, {"key": "/authors/OL2A"}],
        })))
        .mount(&app.mock)
        .await;
    Mock::given(method("GET"))
        .and(path_regex("^/openlibrary/authors/"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"name": "Someone"})))
        .mount(&app.mock)
        .await;

    let isbns: Vec<String> = (0..20).map(nth_isbn).collect();
    let scans = isbns.iter().map(|isbn| lookup(&app, Some(&ann), isbn));
    let burst = futures_util::future::join_all(scans).await;
    let found = burst.iter().filter(|(_, b)| b["status"] == "found").count();
    assert!(found >= 3, "only {found} of 20 scans were answered");

    let (status, next) = lookup(&app, Some(&ann), &nth_isbn(500)).await;
    assert_eq!((status, &next["status"]), (200, &json!("found")), "{next}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_retry_reuses_what_the_timed_out_scan_had_already_fetched(pool: PgPool) {
    // The retry must finish within the deadline even on a loaded machine
    // (it was flaky at 500 ms); the slow author stays well past it.
    let mut u = users(pool).await;
    u.app = u.app.with_lookup_deadline(Duration::from_secs(3));
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL34184A.json"))
        .respond_with(json_response(AUTHOR_FIXTURE).set_delay(Duration::from_secs(30)))
        .up_to_n_times(1)
        .mount(&u.app.mock)
        .await;
    mount_fox(&u.app).await;

    // The book is found, but its author is too slow: no half-filled Edition.
    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "unavailable");
    let asked = requests_to(&u.app, "/openlibrary/isbn").await;

    let (_, body) = lookup(&u.app, Some(&u.ann), FOX).await;
    assert_eq!(body["status"], "found", "{body}");
    assert_eq!(body["edition"]["authors"], json!(["Roald Dahl"]));
    assert_eq!(requests_to(&u.app, "/openlibrary/isbn").await, asked);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_simultaneous_scans_of_a_new_isbn_ask_the_providers_once(pool: PgPool) {
    // The 400 ms provider answer must fit the deadline even under load (it
    // was flaky against the default 500 ms).
    let mut u = users(pool).await;
    u.app = u.app.with_lookup_deadline(Duration::from_secs(3));
    // Slow enough that both scans are under way before the first answer.
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(EDITION_FIXTURE).set_delay(Duration::from_millis(400)))
        .mount(&u.app.mock)
        .await;
    mount_fox(&u.app).await;
    let (a, b) = tokio::join!(
        lookup(&u.app, Some(&u.ann), FOX),
        lookup(&u.app, Some(&u.bob), FOX)
    );
    assert_eq!(a.1["status"], "found", "{}", a.1);
    assert_eq!(a.1["edition"]["id"], b.1["edition"]["id"]);
    assert_eq!(requests_to(&u.app, "/openlibrary/isbn").await, 1);
}
