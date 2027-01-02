//! Open Library: the first provider asked, and what is remembered about it.

use super::*;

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
    assert_eq!(author_names(ed), json!(["Roald Dahl"]));
    assert_eq!(ed["publication_year"], 1988);
    assert_eq!(ed["language"], "eng");
    assert_eq!(
        ed["cover_url"],
        "https://covers.openlibrary.org/b/id/15152634-L.jpg"
    );
    assert_eq!(ed["format"], "physical");
    assert_eq!(ed["page_count"], 96);
    assert_eq!(ed["isbn13"], FOX);
    assert_eq!(ed["source"], "open_library");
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

/// Captured from openlibrary.org on 2026-12-24, whole: `pagination` is "96"
/// and there is no `number_of_pages`.
const PAGINATION_ONLY_FIXTURE: &str =
    include_str!("../fixtures/open_library/edition_fantastic_mr_fox_pagination_only.json");

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn free_text_pagination_is_not_a_page_count(pool: PgPool) {
    let w = users(pool).await;
    let isbn = "9780241677377";
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{isbn}.json")))
        .respond_with(json_response(PAGINATION_ONLY_FIXTURE))
        .mount(&w.app.mock)
        .await;

    let (status, body) = lookup(&w.app, Some(&w.ann), isbn).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found", "{body}");
    assert_eq!(body["edition"]["page_count"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unusable_open_library_page_count_is_dropped(pool: PgPool) {
    let w = users(pool).await;
    for (isbn, (given, kept)) in OTHER_ISBNS.into_iter().zip(page_counts()) {
        let mut doc: Value = serde_json::from_str(EDITION_FIXTURE).unwrap();
        doc["number_of_pages"] = given.clone();
        Mock::given(method("GET"))
            .and(path(format!("/openlibrary/isbn/{isbn}.json")))
            .respond_with(json_response(&doc.to_string()))
            .mount(&w.app.mock)
            .await;

        let (_, body) = lookup(&w.app, Some(&w.ann), isbn).await;
        assert_eq!(body["status"], "found", "{given}: {body}");
        assert_eq!(body["edition"]["page_count"], kept, "{given}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_format_of_an_audiobook_is_audio(pool: PgPool) {
    let w = users(pool).await;
    let cases = [
        (json!("eAudiobook"), "audio"),
        (json!("Audio CD"), "audio"),
        (json!("MP3 CD"), "audio"),
        (json!("Paperback + Audio CD"), "physical"),
        (json!("Hardcover"), "physical"),
        (json!(["Audio CD"]), "physical"),
    ];
    for (isbn, (given, format)) in OTHER_ISBNS.into_iter().zip(cases) {
        let mut doc: Value = serde_json::from_str(EDITION_FIXTURE).unwrap();
        doc["physical_format"] = given.clone();
        Mock::given(method("GET"))
            .and(path(format!("/openlibrary/isbn/{isbn}.json")))
            .respond_with(json_response(&doc.to_string()))
            .mount(&w.app.mock)
            .await;

        let (_, body) = lookup(&w.app, Some(&w.ann), isbn).await;
        assert_eq!(body["status"], "found", "{given}: {body}");
        assert_eq!(body["edition"]["format"], format, "{given}");
    }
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
    assert_eq!(author_names(&body["edition"]), json!([]));
}

/// Valid JSON that would be a hit, were it not larger than the 1 MiB read cap.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_oversized_provider_body_is_unavailable(pool: PgPool) {
    let w = users(pool).await;
    let mut doc: Value = serde_json::from_str(EDITION_FIXTURE).unwrap();
    doc["padding"] = json!("x".repeat(1024 * 1024));
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(&doc.to_string()))
        .expect(1)
        .mount(&w.app.mock)
        .await;
    mount_google(&w.app, google_response(GOOGLE_EMPTY, "max-age=60")).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "unavailable");
}

// The French "A Court of Thorns and Roses": its edition record lists two
// unrelated people next to Sarah J. Maas; its Work lists only her. Captured
// from openlibrary.org on 2026-12-21.

pub(super) const PALAIS: &str = "9782732487595";

const PALAIS_FIXTURE: &str =
    include_str!("../fixtures/open_library/edition_un_palais_d_epines.json");

pub(super) const ACOTAR_WORK_FIXTURE: &str =
    include_str!("../fixtures/open_library/work_a_court_of_thorns_and_roses.json");

const MAAS_FIXTURE: &str = include_str!("../fixtures/open_library/author_sarah_j_maas.json");

/// The edition record and its three authors; the Work is mounted by each test.
pub(super) async fn mount_palais_edition(app: &TestApp) {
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

pub(super) async fn mount_acotar_work(app: &TestApp, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/openlibrary/works/OL17352669W.json"))
        .respond_with(response)
        .mount(&app.mock)
        .await;
}

pub(super) const EDITION_AUTHORS: [&str; 3] = ["Sarah J. Maas", "Lindsey Leavitt", "Robin Mellom"];

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_editions_authors_come_from_its_work(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(ACOTAR_WORK_FIXTURE)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(body["edition"]["title"], "Un palais d'épines et de roses");
    assert_eq!(author_names(&body["edition"]), json!(["Sarah J. Maas"]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_failing_work_falls_back_to_the_edition_records_authors(pool: PgPool) {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, ResponseTemplate::new(500)).await;

    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "found");
    assert_eq!(author_names(&body["edition"]), json!(EDITION_AUTHORS));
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
    assert_eq!(author_names(&body["edition"]), json!(EDITION_AUTHORS));
}

/// Looks up the Palais against a Work with this body and returns its authors.
async fn authors_with_work(pool: PgPool, work: Value) -> Value {
    let w = users(pool).await;
    mount_palais_edition(&w.app).await;
    mount_acotar_work(&w.app, json_response(&work.to_string())).await;
    let (status, body) = lookup(&w.app, Some(&w.ann), PALAIS).await;
    assert_eq!(status, 200, "{body}");
    author_names(&body["edition"])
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
    assert_eq!(author_names(&body["edition"]), json!(EDITION_AUTHORS));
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
    assert_eq!(author_names(&body["edition"]), json!(["Roald Dahl"]));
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

    // A minute short of 7 days it still answers, a minute past it has expired.
    // The bypass above rewrote the miss, so the 7 days count from there.
    let minute = time::Duration::minutes(1);
    w.app.clock.advance(time::Duration::days(7) - minute);
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found");
    assert_eq!(requests_to(&w.app, "/openlibrary").await, 2);

    w.app.clock.advance(minute * 2);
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
async fn a_looked_up_edition_links_authors_a_user_can_then_pick(pool: PgPool) {
    let w = users(pool).await;
    mount_fox(&w.app).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    let ed = &body["edition"];
    assert_eq!(author_names(ed), json!(["Roald Dahl"]));

    // The User picks that Author for their own Edition.
    let authors = json!([{ "id": ed["authors"][0]["id"] }]);
    let manual = json!({ "title": "Mine", "format": "ebook", "authors": authors });
    let (_, mine) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(manual)).await;
    assert_eq!(mine["authors"], ed["authors"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_three_open_library_authors_are_asked_for(pool: PgPool) {
    let w = users(pool).await;
    let authors: Vec<Value> = (1..=4)
        .map(|n| json!({ "key": format!("/authors/OL{n}A") }))
        .collect();
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(
            &json!({ "title": "Many hands", "authors": authors }).to_string(),
        ))
        .mount(&w.app.mock)
        .await;
    for n in 1..=4 {
        Mock::given(method("GET"))
            .and(path(format!("/openlibrary/authors/OL{n}A.json")))
            .respond_with(json_response(
                &json!({ "name": format!("Author {n}") }).to_string(),
            ))
            .mount(&w.app.mock)
            .await;
    }

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        author_names(&body["edition"]),
        json!(["Author 1", "Author 2", "Author 3"]),
        "{body}"
    );
    assert_eq!(requests_to(&w.app, "/openlibrary/authors").await, 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cover_id_that_is_not_positive_is_skipped(pool: PgPool) {
    let w = users(pool).await;
    let mut edition: serde_json::Value = serde_json::from_str(EDITION_FIXTURE).unwrap();
    edition["covers"] = json!([-1, 0, 42]);
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(&edition.to_string()))
        .mount(&w.app.mock)
        .await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        body["edition"]["cover_url"], "https://covers.openlibrary.org/b/id/42-L.jpg",
        "{body}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_long_open_library_title_is_stored_truncated(pool: PgPool) {
    let w = users(pool).await;
    let (long, kept) = long_title();
    Mock::given(method("GET"))
        .and(path(format!("/openlibrary/isbn/{FOX}.json")))
        .respond_with(json_response(&json!({ "title": long }).to_string()))
        .mount(&w.app.mock)
        .await;
    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["edition"]["title"], kept);
}
