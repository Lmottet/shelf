//! Editions: manual (private to their creator) and shared (Admin-edited).

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

// ---- POST /editions (manual) -----------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_creates_a_manual_ebook_edition_without_an_isbn(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({
        "title": "Obscure Ebook",
        "authors": [{ "name": "A. Writer" }],
        "format": "ebook",
        "publication_year": 2019,
        "language": "eng",
    });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    assert_eq!(ed["title"], "Obscure Ebook");
    assert_eq!(author_names(&ed), json!(["A. Writer"]));
    assert_eq!(ed["format"], "ebook");
    assert_eq!(ed["source"], "manual");
    assert_eq!(ed["isbn13"], json!(null));
    assert_eq!(ed["admin_locked"], false);
    let id: uuid::Uuid = ed["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(id.get_version_num(), 7);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn creating_a_manual_edition_requires_login(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({ "title": "X", "format": "ebook" });
    let (status, _) = api(&u.app, "POST", "/editions", None, Some(body)).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn invalid_manual_edition_input_is_a_422(pool: PgPool) {
    let u = users(pool).await;
    for bad in [
        json!({ "title": "  ", "format": "ebook" }),
        json!({ "title": "X", "format": "ebook", "isbn13": "9780140328722" }), // bad checksum
        json!({ "title": "X", "format": "ebook", "isbn13": "9770140328720" }), // 977 (ISSN)
        json!({ "title": "X", "format": "ebook", "language": "english" }),
        json!({ "title": "X", "format": "ebook", "publication_year": 0 }),
        json!({ "title": "X", "format": "ebook", "authors": [{ "name": "" }] }),
        json!({ "title": "X", "format": "ebook", "cover_url": "http://covers.example/1.jpg" }),
        json!({ "title": "X", "format": "ebook", "cover_url": "javascript:alert(1)" }),
        json!({ "title": "X", "format": "ebook", "cover_url": "not a url" }),
        json!({ "title": "X", "format": "ebook", "cover_url": format!("https://covers.example/{}", "a".repeat(2100)) }),
    ] {
        let (status, body) =
            api(&u.app, "POST", "/editions", Some(&u.ann), Some(bad.clone())).await;
        assert_eq!(status, 422, "{bad} -> {body}");
    }
}

/// A manual ISBN is read the way a scan is: hyphens and an ISBN-10 are fine.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_isbn_is_normalised_like_a_scanned_one(pool: PgPool) {
    let u = users(pool).await;
    for typed in ["0-14-032872-6", "978-0-14-032872-1"] {
        let body = json!({ "title": "X", "format": "ebook", "isbn13": typed });
        let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
        assert_eq!(status, 201, "{typed} -> {ed}");
        assert_eq!(ed["isbn13"], "9780140328721");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_isbn_never_occupies_the_shared_slot(pool: PgPool) {
    let u = users(pool.clone()).await;
    let body = json!({ "title": "Mine", "format": "physical", "isbn13": "9780140328721" });
    let (status, ed) = api(
        &u.app,
        "POST",
        "/editions",
        Some(&u.ann),
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, 201, "{ed}");
    assert_eq!(ed["isbn13"], "9780140328721");
    // Bob can make his own with the same ISBN, and a shared Edition can still
    // take the shared slot.
    let (status, _) = api(&u.app, "POST", "/editions", Some(&u.bob), Some(body)).await;
    assert_eq!(status, 201);
    shared_edition(&pool, "9780140328721", "Shared").await;
    let (shared, manual): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE isbn13 IS NOT NULL),
                count(*) FILTER (WHERE manual_isbn13 IS NOT NULL) FROM editions",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((shared, manual), (1, 2));
}

// ---- GET /editions/{id} ----------------------------------------------------

async fn manual_for(u: &Users, bearer: &str) -> String {
    let body = json!({ "title": "Private Audio", "format": "audio" });
    let (_, ed) = api(&u.app, "POST", "/editions", Some(bearer), Some(body)).await;
    ed["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_reads_shared_editions_and_their_own_manual_ones(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let (status, ed) = api(
        &u.app,
        "GET",
        &format!("/editions/{shared}"),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(ed["title"], "Shared");
    assert_eq!(ed["isbn13"], "9780140328721");
    assert_eq!(ed["source"], "open_library");
    assert_eq!(ed["is_manual"], false);
    let manual = manual_for(&u, &u.ann).await;
    let (status, ed) = api(
        &u.app,
        "GET",
        &format!("/editions/{manual}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(ed["is_manual"], true);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_an_edition_requires_login(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let (status, _) = api(&u.app, "GET", &format!("/editions/{shared}"), None, None).await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn manual_editions_are_invisible_to_other_users_even_admins(pool: PgPool) {
    let u = users(pool).await;
    let manual = manual_for(&u, &u.ann).await;
    let missing = uuid::Uuid::now_v7();
    let mut seen = Vec::new();
    for (who, id) in [
        (&u.bob, manual.clone()),
        (&u.admin, manual),
        (&u.bob, missing.to_string()),
    ] {
        let (status, mut problem) =
            api(&u.app, "GET", &format!("/editions/{id}"), Some(who), None).await;
        problem.as_object_mut().unwrap().remove("request_id");
        seen.push((status, problem));
    }
    assert_eq!(seen[0].0, 404);
    assert_eq!(seen[0], seen[2]);
    assert_eq!(seen[1], seen[2]);
}

// ---- PATCH /editions/{id} (Admin) -------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_corrects_a_shared_edition_and_locks_it(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Wrong Title").await;
    let patch = json!({
        "title": "Right Title",
        "authors": [{ "name": "Real Author" }],
        "cover_url": "https://covers.example/1.jpg",
        "format": "audio",
        "publication_year": 1988,
        "language": "fre",
    });
    let (status, ed) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{shared}"),
        Some(&u.admin),
        Some(patch),
    )
    .await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["title"], "Right Title");
    assert_eq!(author_names(&ed), json!(["Real Author"]));
    assert_eq!(ed["cover_url"], "https://covers.example/1.jpg");
    assert_eq!(ed["format"], "audio");
    assert_eq!(ed["publication_year"], 1988);
    assert_eq!(ed["language"], "fre");
    assert_eq!(ed["admin_locked"], true);
    assert_eq!(ed["isbn13"], "9780140328721");
    // A partial edit leaves the rest alone and clears null fields.
    let (_, ed) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{shared}"),
        Some(&u.admin),
        Some(json!({ "cover_url": null })),
    )
    .await;
    assert_eq!(ed["cover_url"], json!(null));
    assert_eq!(ed["title"], "Right Title");
    let (_, ed) = api(
        &u.app,
        "GET",
        &format!("/editions/{shared}"),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(ed["title"], "Right Title");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn editing_a_shared_edition_requires_login(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let (status, _) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{shared}"),
        None,
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn users_cannot_edit_shared_editions(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let (status, _) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{shared}"),
        Some(&u.ann),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, 403);
    let (_, ed) = api(
        &u.app,
        "GET",
        &format!("/editions/{shared}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(ed["title"], "T");
    assert_eq!(ed["admin_locked"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_cannot_edit_a_users_manual_edition(pool: PgPool) {
    let u = users(pool).await;
    let manual = manual_for(&u, &u.ann).await;
    let (status, _) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{manual}"),
        Some(&u.admin),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = api(
        &u.app,
        "PATCH",
        &format!("/editions/{manual}"),
        Some(&u.ann),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, 403);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_invalid_admin_edit_is_a_422_and_unlocked_stays_unlocked(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    for bad in [
        json!({ "title": "" }),
        json!({ "title": null }),
        json!({ "language": "xx" }),
        json!({ "format": "vinyl" }),
        json!({ "cover_url": "http://covers.example/1.jpg" }),
        json!({ "cover_url": "data:image/png;base64,AAAA" }),
    ] {
        let (status, _) = api(
            &u.app,
            "PATCH",
            &format!("/editions/{shared}"),
            Some(&u.admin),
            Some(bad.clone()),
        )
        .await;
        assert!(status == 422, "{bad} -> {status}");
    }
    let (_, ed) = api(
        &u.app,
        "GET",
        &format!("/editions/{shared}"),
        Some(&u.admin),
        None,
    )
    .await;
    assert_eq!(ed["admin_locked"], false);
}

/// Unlike the text limits, the cover URL's is in bytes.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_longest_cover_url_fits_the_database_and_no_longer_one(pool: PgPool) {
    let u = users(pool.clone()).await;
    let base = "https://covers.example/";
    let longest = format!("{base}a{}", "é".repeat((2048 - base.len() - 1) / 2));
    assert_eq!(longest.len(), 2048);
    let body = json!({ "title": "X", "format": "ebook", "cover_url": longest });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    let sql = "UPDATE editions SET cover_url = $1";
    assert_eq!(
        refused_by(&pool, sql, &format!("{longest}a"))
            .await
            .as_deref(),
        Some("editions_cover_url_length")
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_title_has_at_most_500_characters_on_create(pool: PgPool) {
    let u = users(pool).await;
    for (length, expected) in [(500, 201), (501, 422)] {
        let body = json!({ "title": "é".repeat(length), "format": "ebook" });
        let (status, got) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
        assert_eq!(status, expected, "{length} -> {got}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_title_has_at_most_500_characters_on_correction(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}");
    for (length, expected) in [(500, 200), (501, 422)] {
        let body = json!({ "title": "é".repeat(length) });
        let (status, got) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
        assert_eq!(status, expected, "{length} -> {got}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_database_refuses_a_title_over_500_characters(pool: PgPool) {
    shared_edition(&pool, "9780140328721", &"é".repeat(500)).await;
    let sql = "UPDATE editions SET title = $1";
    assert_eq!(
        refused_by(&pool, sql, &"é".repeat(501)).await.as_deref(),
        Some("editions_title_length")
    );
}

/// Titles stored before the app had a limit are cut to it.
#[sqlx::test(migrations = false)]
async fn the_migration_shortens_over_long_titles(pool: PgPool) {
    migrations::before(&pool, "title_length").await;
    let exact = "é".repeat(500);
    let cases = [
        ("9780140328721", "é".repeat(600), exact.clone()),
        ("9780306406157", exact.clone(), exact.clone()),
        // The cut lands after a space, which a stored title never ends with.
        (
            "9781861972712",
            format!("{} tail", "é".repeat(499)),
            "é".repeat(499),
        ),
    ];
    let mut seeded = Vec::new();
    for (isbn13, before, after) in cases {
        seeded.push((shared_edition(&pool, isbn13, &before).await, after));
    }
    migrations::rest(&pool).await;
    for (id, expected) in seeded {
        let title: String = sqlx::query_scalar("SELECT title FROM editions WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(title, expected);
    }
    let valid: bool = sqlx::query_scalar(
        "SELECT convalidated FROM pg_constraint WHERE conname = 'editions_title_length'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(valid, "the CHECK was never validated");
}

// ---- Length ------------------------------------------------------------------

/// An Edition's page count, chapter count and duration.
fn length_of(edition: &Value) -> Value {
    json!([
        edition["page_count"],
        edition["chapter_count"],
        edition["duration_minutes"]
    ])
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_takes_its_length_and_has_none_by_default(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let path = format!("/editions/{shared}");
    let (_, ed) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    for field in ["page_count", "chapter_count", "duration_minutes"] {
        assert_eq!(ed.get(field), Some(&Value::Null), "{field}: {ed}");
    }
    let body = json!({ "title": "X", "format": "audio", "page_count": 100_000,
        "chapter_count": 10_000, "duration_minutes": 100_000 });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    assert_eq!(length_of(&ed), json!([100_000, 10_000, 100_000]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_admin_correction_sets_keeps_and_clears_the_length(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}");
    for (patch, expected) in [
        (
            json!({ "page_count": 96, "chapter_count": 12, "duration_minutes": 65 }),
            json!([96, 12, 65]),
        ),
        (json!({ "page_count": 100 }), json!([100, 12, 65])),
        (
            json!({ "chapter_count": null, "duration_minutes": null }),
            json!([100, null, null]),
        ),
        (json!({ "page_count": null }), json!([null, null, null])),
    ] {
        let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(patch)).await;
        assert_eq!(status, 200, "{ed}");
        assert_eq!(length_of(&ed), expected);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_fill_sets_a_missing_length_and_keeps_a_set_one(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}/length");
    let (status, ed) = api(
        &u.app,
        "POST",
        &path,
        Some(&u.ann),
        Some(json!({ "page_count": 96 })),
    )
    .await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(length_of(&ed), json!([96, null, null]));
    assert_eq!(ed["admin_locked"], false);
    let body = json!({ "page_count": 120, "chapter_count": 12 });
    let (status, ed) = api(&u.app, "POST", &path, Some(&u.bob), Some(body)).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(length_of(&ed), json!([96, 12, null]));
    let body = json!({ "page_count": null, "duration_minutes": 65 });
    let (status, ed) = api(&u.app, "POST", &path, Some(&u.bob), Some(body)).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(length_of(&ed), json!([96, 12, 65]));
    let (_, read) = api(
        &u.app,
        "GET",
        &format!("/editions/{shared}"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(length_of(&read), json!([96, 12, 65]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_creator_of_a_manual_edition_overwrites_and_clears_its_length(pool: PgPool) {
    let u = users(pool).await;
    let id = manual_for(&u, &u.ann).await;
    let path = format!("/editions/{id}/length");
    for (body, expected) in [
        (
            json!({ "page_count": 96, "chapter_count": 12 }),
            json!([96, 12, null]),
        ),
        (json!({ "page_count": 100 }), json!([100, 12, null])),
        (
            json!({ "chapter_count": null, "duration_minutes": 65 }),
            json!([100, null, 65]),
        ),
    ] {
        let (status, ed) = api(&u.app, "POST", &path, Some(&u.ann), Some(body)).await;
        assert_eq!(status, 200, "{ed}");
        assert_eq!(length_of(&ed), expected);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn filling_a_length_requires_login(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let path = format!("/editions/{shared}/length");
    let (status, _) = api(
        &u.app,
        "POST",
        &path,
        None,
        Some(json!({ "page_count": 1 })),
    )
    .await;
    assert_eq!(status, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_manual_edition_and_an_unknown_one_cannot_be_filled(pool: PgPool) {
    let u = users(pool).await;
    let manual = manual_for(&u, &u.ann).await;
    for (who, id) in [
        (&u.bob, manual.clone()),
        (&u.admin, manual.clone()),
        (&u.bob, uuid::Uuid::now_v7().to_string()),
    ] {
        let path = format!("/editions/{id}/length");
        let body = json!({ "page_count": 5 });
        let (status, got) = api(&u.app, "POST", &path, Some(who), Some(body)).await;
        assert_eq!(status, 404, "{got}");
    }
    let path = format!("/editions/{manual}");
    let (_, ed) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(ed["page_count"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_length_that_is_not_a_positive_whole_number_within_its_cap_is_a_422(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let correct = format!("/editions/{shared}");
    let fill = format!("/editions/{shared}/length");
    for (field, cap) in [
        ("page_count", 100_000_i64),
        ("chapter_count", 10_000),
        ("duration_minutes", 100_000),
    ] {
        for bad in [
            json!(0),
            json!(-1),
            json!(1.5),
            json!("12"),
            json!(cap + 1),
            json!(4_294_967_297_i64),
        ] {
            let patch = json!({ field: bad });
            let mut create = patch.clone();
            create["title"] = json!("X");
            create["format"] = json!("ebook");
            for (method, path, who, body) in [
                ("POST", "/editions", &u.ann, create),
                ("PATCH", correct.as_str(), &u.admin, patch.clone()),
                ("POST", fill.as_str(), &u.ann, patch.clone()),
            ] {
                let (status, problem) = api(&u.app, method, path, Some(who), Some(body)).await;
                assert_eq!(status, 422, "{method} {field}={bad} -> {problem}");
                let detail = problem["detail"].as_str().unwrap();
                assert!(detail.contains(field), "{field}={bad}: {detail}");
                assert!(
                    detail.contains(&format!("from 1 to {cap}")),
                    "{field}={bad}: {detail}"
                );
            }
        }
    }
    let (_, ed) = api(&u.app, "GET", &correct, Some(&u.ann), None).await;
    assert_eq!(length_of(&ed), json!([null, null, null]));
    assert_eq!(ed["admin_locked"], false);
}

// ---- how many Authors one Edition lists ------------------------------------

fn typed_authors(n: usize) -> Value {
    (0..n)
        .map(|i| json!({ "name": format!("Writer {i}") }))
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_lists_at_most_50_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let body = |n| json!({ "title": "X", "format": "ebook", "authors": typed_authors(n) });

    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body(50))).await;
    assert_eq!(status, 201, "{ed}");
    let (status, problem) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body(51))).await;
    assert_eq!(status, 422, "{problem}");

    let id = ed["id"].as_str().unwrap();
    let too_many = json!({ "authors": typed_authors(51) });
    let path = format!("/editions/{id}/authors");
    let (status, problem) = api(&u.app, "PUT", &path, Some(&u.ann), Some(too_many)).await;
    assert_eq!(status, 422, "{problem}");

    let authors: i64 = sqlx::query_scalar("SELECT count(*) FROM authors")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(authors, 50);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_correction_lists_at_most_50_authors(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "T").await;
    let body = json!({ "authors": typed_authors(51) });
    let path = format!("/editions/{shared}");
    let (status, problem) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 422, "{problem}");
}

// ---- Editing and deleting your manual Edition ----------------------------------

async fn manual_edition(u: &Users, bearer: &str) -> String {
    let body = json!({ "title": "Dnue", "format": "physical", "authors": [{ "name": "F. H." }] });
    let (status, edition) = api(&u.app, "POST", "/editions", Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{edition}");
    format!("/me/editions/{}", edition["id"].as_str().unwrap())
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_creator_repairs_every_field_of_a_manual_edition(pool: PgPool) {
    let u = users(pool).await;
    let path = manual_edition(&u, &u.ann).await;
    let changes = json!({
        "title": "Dune", "format": "ebook", "cover_url": "https://example.com/d.jpg",
        "publication_year": 1965, "language": "eng", "isbn13": "0-441-17271-7",
    });
    let (status, edition) = api(&u.app, "PATCH", &path, Some(&u.ann), Some(changes)).await;
    assert_eq!(status, 200, "{edition}");
    assert_eq!(edition["title"], "Dune");
    assert_eq!(edition["format"], "ebook");
    assert_eq!(edition["publication_year"], 1965);
    assert_eq!(edition["language"], "eng");
    assert_eq!(edition["isbn13"], "9780441172719");
    assert_eq!(edition["admin_locked"], false);

    // What is absent stays, and `null` clears what can be.
    let changes = json!({ "isbn13": null, "cover_url": null });
    let (status, edition) = api(&u.app, "PATCH", &path, Some(&u.ann), Some(changes)).await;
    assert_eq!(status, 200, "{edition}");
    assert_eq!(edition["title"], "Dune");
    assert_eq!(edition["isbn13"], Value::Null);
    assert_eq!(edition["cover_url"], Value::Null);
    for body in [json!({ "title": null }), json!({ "format": null })] {
        let (status, problem) = api(&u.app, "PATCH", &path, Some(&u.ann), Some(body)).await;
        assert_eq!(status, 422, "{problem}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_is_deleted_only_while_no_item_uses_it(pool: PgPool) {
    let u = users(pool).await;
    let path = manual_edition(&u, &u.ann).await;
    let edition = path.rsplit('/').next().unwrap();
    let body = json!({ "edition_id": edition, "ownership": "wishlist" });
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{item}");

    let (status, problem) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!((status, &problem["code"]), (409, &json!("edition_in_use")));

    let item = format!("/me/library/items/{}", item["id"].as_str().unwrap());
    assert_eq!(
        api(&u.app, "DELETE", &item, Some(&u.ann), None).await.0,
        204
    );
    assert_eq!(
        api(&u.app, "DELETE", &path, Some(&u.ann), None).await.0,
        204
    );
    let shared = format!("/editions/{edition}");
    assert_eq!(api(&u.app, "GET", &shared, Some(&u.ann), None).await.0, 404);
    assert_eq!(
        api(&u.app, "DELETE", &path, Some(&u.ann), None).await.0,
        404
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_manual_edition_is_nobody_elses_to_edit_or_delete(pool: PgPool) {
    let u = users(pool).await;
    let path = manual_edition(&u, &u.ann).await;
    let shared = shared_edition(&u.pool, "9780140328721", "Matilda").await;
    let shared = format!("/me/editions/{shared}");
    let changes = json!({ "title": "Mine now" });
    for (method, body) in [("PATCH", Some(changes)), ("DELETE", None)] {
        for (path, bearer, want) in [
            (&path, None, 401),
            (&path, Some(&u.bob), 404),
            (&path, Some(&u.admin), 404),
            (&shared, Some(&u.ann), 404),
        ] {
            let bearer = bearer.map(String::as_str);
            let (status, answer) = api(&u.app, method, path, bearer, body.clone()).await;
            assert_eq!(status, want, "{method} {path}: {answer}");
        }
    }
}
