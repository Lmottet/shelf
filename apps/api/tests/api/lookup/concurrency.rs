//! Deadlines, simultaneous scans and many scans at once.

use super::*;
use shelf_api::isbn::Isbn13;

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_slow_provider_is_unavailable_within_the_deadline(pool: PgPool) {
    let mut w = users(pool).await;
    w.app = w.app.with_lookup_deadline(Duration::from_millis(500));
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

/// Another instance saves the Edition while this scan is still asking the
/// providers: the row that is there wins, and nothing is hung off it.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_a_scan_that_loses_the_insert_race_writes_no_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    Mock::given(method("GET"))
        .and(path("/openlibrary/authors/OL34184A.json"))
        .respond_with(json_response(AUTHOR_FIXTURE).set_delay(Duration::from_secs(1)))
        .up_to_n_times(1)
        .mount(&u.app.mock)
        .await;
    mount_fox(&u.app).await;

    let winner = async {
        while requests_to(&u.app, "/openlibrary/authors").await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        shared_edition(&pool, FOX, "Already there").await
    };
    let ((status, body), winner) = tokio::join!(lookup(&u.app, Some(&u.ann), FOX), winner);

    assert_eq!((status, &body["status"]), (200, &json!("found")), "{body}");
    assert_eq!(body["edition"]["id"], json!(winner));
    assert_eq!(body["edition"]["authors"], json!([]));
    let written: i64 = sqlx::query_scalar("SELECT count(*) FROM authors")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(written, 0);
}

/// The `n`th of a run of valid ISBN-13s.
fn nth_isbn(n: usize) -> String {
    let body = format!("97800000{n:04}");
    (0..10)
        .map(|check| format!("{body}{check}"))
        .find(|isbn| Isbn13::parse(isbn).is_some())
        .expect("one check digit is right")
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
    // A lower bound, not a count: 1000 ms at one call per 50 ms is about 20
    // calls, or six books of three calls each if none were spent on books that
    // then run out of time. Half of that is left for a loaded machine.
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
    assert_eq!(author_names(&body["edition"]), json!(["Roald Dahl"]));
    assert_eq!(requests_to(&u.app, "/openlibrary/isbn").await, asked);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_simultaneous_scans_of_a_new_isbn_ask_the_providers_once(pool: PgPool) {
    let u = users(pool).await;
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

/// The interval from `Config` reaches both providers' clients.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn timing_calls_to_each_provider_are_spaced_as_configured(pool: PgPool) {
    let app = TestApp::with_env(
        pool,
        &[
            ("PROVIDER_MIN_INTERVAL_MS", "300"),
            ("ISBN_LOOKUP_DEADLINE_MS", "5000"),
        ],
    )
    .await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;

    // Open Library: the ISBN, its Work and its author are three calls.
    mount_fox(&app).await;
    let started = Instant::now();
    let (_, body) = lookup(&app, Some(&ann), FOX).await;
    assert_eq!(body["status"], "found", "{body}");
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(600), "Open Library: {took:?}");

    // Google Books, on its own: confirming an ISBN nothing is held for asks
    // Google and nobody else.
    app.mock.reset().await;
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(json_response(GOOGLE_EMPTY))
        .mount(&app.mock)
        .await;
    let started = Instant::now();
    for n in 0..3 {
        let (status, body) = confirm(&app, Some(&ann), &nth_isbn(n)).await;
        assert_eq!(status, 404, "{body}");
    }
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(600), "Google Books: {took:?}");
}
