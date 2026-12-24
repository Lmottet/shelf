//! The Google Books fallback and confirming its candidate. Fixtures are
//! hand-written from the documented volumes shape (no API key was available);
//! see `fixtures/google_books/README.md`.

use super::*;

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
    assert_eq!(c.get("page_count"), None, "{c}");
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
    w.app
        .clock
        .advance(time::Duration::minutes(9) + time::Duration::seconds(50));
    let (_, third) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(third["status"], "candidate");
    assert_eq!(requests_to(&w.app, "/books/").await, 1);

    w.app.clock.advance(time::Duration::seconds(20));
    let (_, fourth) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(fourth["status"], "candidate");
    assert_eq!(requests_to(&w.app, "/books/").await, 2);
}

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
    assert_eq!(ed["page_count"], 96);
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
    // It had no page count, and the candidate's does not fill it.
    assert_eq!(ed["page_count"], Value::Null);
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
    assert_eq!(items, json!([]));
}

async fn scan_google_as(w: &Users, bearer: &str) {
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=3600")).await;
    let (_, body) = lookup(&w.app, Some(bearer), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_confirmed_candidate_joins_the_authors_shelf_already_knows(pool: PgPool) {
    let w = users(pool).await;
    let manual =
        json!({ "title": "Mine", "format": "ebook", "authors": [{ "name": "ROALD DAHL" }] });
    let (_, mine) = api(&w.app, "POST", "/editions", Some(&w.ann), Some(manual)).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=60")).await;
    lookup(&w.app, Some(&w.ann), FOX).await;

    let (status, body) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["authors"], mine["authors"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_three_google_authors_are_kept(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    let mut volumes: Value = serde_json::from_str(GOOGLE_FIXTURE).unwrap();
    volumes["items"][0]["volumeInfo"]["authors"] = json!(["One", "Two", "Three", "Four"]);
    mount_google(&w.app, google_response(&volumes.to_string(), "max-age=60")).await;

    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(
        body["candidate"]["authors"],
        json!(["One", "Two", "Three"]),
        "{body}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn google_is_retried_once_on_5xx(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    Mock::given(method("GET"))
        .and(path("/books/volumes"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&w.app.mock)
        .await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=60")).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
    assert_eq!(requests_to(&w.app, "/books/").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn google_gets_two_tries_on_5xx_and_one_on_4xx(pool: PgPool) {
    let w = users(pool).await;
    for (status, tries) in [(503, 2), (403, 1), (429, 1)] {
        w.app.mock.reset().await;
        mount_isbn_status(&w.app, FOX, 404).await;
        mount_google(&w.app, ResponseTemplate::new(status)).await;
        let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
        assert_eq!(body["status"], "unavailable", "{status}");
        assert_eq!(requests_to(&w.app, "/books/").await, tries, "{status}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_retry_that_finds_a_candidate_forgets_the_miss(pool: PgPool) {
    let w = users(pool).await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_EMPTY, "max-age=60")).await;
    let (_, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(body["status"], "not_found", "{body}");

    w.app.mock.reset().await;
    mount_isbn_status(&w.app, FOX, 404).await;
    mount_google(&w.app, google_response(GOOGLE_FIXTURE, "max-age=3600")).await;
    let retry = json!({ "isbn": FOX, "bypass_miss_cache": true });
    let (_, body) = api(
        &w.app,
        "POST",
        "/editions/lookup",
        Some(&w.ann),
        Some(retry),
    )
    .await;
    assert_eq!(body["status"], "candidate", "{body}");

    // A plain scan now gets the candidate too, not the old miss.
    let (_, body) = lookup(&w.app, Some(&w.bob), FOX).await;
    assert_eq!(body["status"], "candidate", "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_long_google_title_is_offered_and_stored_truncated(pool: PgPool) {
    let w = users(pool).await;
    let (long, kept) = long_title();
    mount_isbn_status(&w.app, FOX, 404).await;
    let volume = json!({ "items": [{ "volumeInfo": {
        "title": long,
        "industryIdentifiers": [{ "type": "ISBN_13", "identifier": FOX }],
    } }] });
    mount_google(&w.app, json_response(&volume.to_string())).await;
    let (status, body) = lookup(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["candidate"]["title"], kept);
    let (status, body) = confirm(&w.app, Some(&w.ann), FOX).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["title"], kept);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unusable_google_page_count_is_dropped(pool: PgPool) {
    let w = users(pool).await;
    for (isbn, (given, kept)) in OTHER_ISBNS.into_iter().zip(page_counts()) {
        let mut volumes: Value = serde_json::from_str(&GOOGLE_FIXTURE.replace(FOX, isbn)).unwrap();
        volumes["items"][0]["volumeInfo"]["pageCount"] = given.clone();
        Mock::given(method("GET"))
            .and(path("/books/volumes"))
            .and(query_param("q", format!("isbn:{isbn}")))
            .respond_with(google_response(&volumes.to_string(), "max-age=60"))
            .mount(&w.app.mock)
            .await;

        let (_, body) = lookup(&w.app, Some(&w.ann), isbn).await;
        assert_eq!(body["status"], "candidate", "{given}: {body}");
        let (status, ed) = confirm(&w.app, Some(&w.ann), isbn).await;
        assert_eq!(status, 200, "{given}: {ed}");
        assert_eq!(ed["page_count"], kept, "{given}");
    }
}
