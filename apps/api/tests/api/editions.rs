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
    let body = json!({ "title": "X", "format": "ebook", "isbn13": "0-14-032872-6" });
    let (status, ed) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{ed}");
    assert_eq!(ed["isbn13"], "9780140328721");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_isbn_names_one_edition(pool: PgPool) {
    let u = users(pool.clone()).await;
    shared_edition(&pool, "9780306406157", "Shared").await;
    let body = |isbn| json!({ "title": "Mine", "format": "physical", "isbn13": isbn });
    let mine = body("9780140328721");
    let (status, ed) = api(
        &u.app,
        "POST",
        "/editions",
        Some(&u.ann),
        Some(mine.clone()),
    )
    .await;
    assert_eq!(status, 201, "{ed}");
    for taken in [mine, body("9780306406157")] {
        let (status, problem) = api(&u.app, "POST", "/editions", Some(&u.bob), Some(taken)).await;
        assert_eq!((status, &problem["code"]), (409, &json!("conflict")));
    }
}

// ---- GET /editions/{id} ----------------------------------------------------

async fn manual_for(u: &Users, bearer: &str) -> String {
    let body = json!({ "title": "Private Audio", "format": "audio" });
    let ed = create_manual_edition(u, bearer, body).await;
    ed["id"].as_str().unwrap().to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_user_reads_every_edition(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let manual = manual_for(&u, &u.ann).await;
    for (id, is_manual) in [(shared.to_string(), false), (manual, true)] {
        let path = format!("/editions/{id}");
        let (status, ed) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
        assert_eq!(status, 200, "{ed}");
        assert_eq!(ed["is_manual"], is_manual);
    }
    let unknown = format!("/editions/{}", uuid::Uuid::now_v7());
    assert_eq!(
        api(&u.app, "GET", &unknown, Some(&u.bob), None).await.0,
        404
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_an_edition_requires_login(pool: PgPool) {
    let u = users(pool.clone()).await;
    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let (status, _) = api(&u.app, "GET", &format!("/editions/{shared}"), None, None).await;
    assert_eq!(status, 401);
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
async fn an_admin_corrects_a_manual_edition_and_sets_its_isbn(pool: PgPool) {
    let u = users(pool.clone()).await;
    let manual = manual_for(&u, &u.ann).await;
    let path = format!("/editions/{manual}");
    let patch = async |who: &str, body| api(&u.app, "PATCH", &path, Some(who), Some(body)).await;

    assert_eq!(patch(&u.ann, json!({ "title": "x" })).await.0, 403);
    let changes = json!({ "title": "Dune", "isbn13": "0-441-17271-7" });
    let (status, ed) = patch(&u.admin, changes).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["title"], "Dune");
    assert_eq!(ed["isbn13"], "9780441172719");
    let (status, ed) = patch(&u.admin, json!({ "isbn13": null })).await;
    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["isbn13"], Value::Null);

    let shared = shared_edition(&pool, "9780140328721", "Shared").await;
    let (status, problem) = patch(&u.admin, json!({ "isbn13": "9780140328721" })).await;
    assert_eq!((status, &problem["code"]), (409, &json!("conflict")));
    // A provider's Edition is identified by its ISBN.
    let shared = format!("/editions/{shared}");
    let body = Some(json!({ "isbn13": "9780306406157" }));
    let (status, problem) = api(&u.app, "PATCH", &shared, Some(&u.admin), body).await;
    assert_eq!((status, &problem["code"]), (422, &json!("validation")));
}

/// What the next release writes for an Audible import: no provider has it, so
/// it is read and corrected like a manual one.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_audible_edition_is_corrected_like_a_manual_one(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = manual_for(&u, &u.ann).await;
    sqlx::query("UPDATE editions SET source = 'audible' WHERE id = $1::uuid")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let path = format!("/editions/{id}");

    let body = Some(json!({ "isbn13": "9780441172719" }));
    let (status, ed) = api(&u.app, "PATCH", &path, Some(&u.admin), body).await;

    assert_eq!(status, 200, "{ed}");
    assert_eq!(ed["source"], "audible");
    assert_eq!(ed["is_manual"], true);
    assert_eq!(ed["isbn13"], "9780441172719");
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
async fn any_user_fills_what_a_manual_edition_lacks_and_an_unknown_one_is_a_404(pool: PgPool) {
    let u = users(pool).await;
    let manual = manual_for(&u, &u.ann).await;
    let path = format!("/editions/{manual}/length");
    for (who, pages) in [(&u.bob, 96), (&u.ann, 100)] {
        let body = json!({ "page_count": pages });
        let (status, ed) = api(&u.app, "POST", &path, Some(who), Some(body)).await;
        assert_eq!(status, 200, "{ed}");
        assert_eq!(ed["page_count"], 96);
    }
    let unknown = format!("/editions/{}/length", uuid::Uuid::now_v7());
    let body = json!({ "page_count": 5 });
    assert_eq!(
        api(&u.app, "POST", &unknown, Some(&u.bob), Some(body))
            .await
            .0,
        404
    );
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
    let path = format!("/editions/{id}");
    let (status, problem) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(too_many)).await;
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

/// Manual Editions written before they were like any other take their ISBN. Of
/// two with one ISBN the older takes it, and none takes one a provider's Edition
/// holds.
#[sqlx::test(migrations = false)]
async fn the_migration_shares_manual_editions(pool: PgPool) {
    migrations::before(&pool, "manual_editions_shared").await;
    let ann = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email, google_sub, role, created_at)
         VALUES ($1, 'ann@example.com', 'sub-ann', 'member', now())",
    )
    .bind(ann)
    .execute(&pool)
    .await
    .unwrap();
    let seed = async |title: &str, shared: Option<&str>, manual: Option<&str>, days: i32| {
        sqlx::query(
            "INSERT INTO editions
                 (id, title, format, isbn13, manual_isbn13, source, created_by, created_at)
             VALUES (gen_random_uuid(), $1, 'physical', $2, $3,
                     CASE WHEN $2::text IS NULL THEN 'manual' ELSE 'open_library' END,
                     CASE WHEN $2::text IS NULL THEN $4::uuid END,
                     now() - make_interval(days => $5))",
        )
        .bind(title)
        .bind(shared)
        .bind(manual)
        .bind(ann)
        .bind(days)
        .execute(&pool)
        .await
        .unwrap();
    };
    seed("Older", None, Some("9780140328721"), 2).await;
    seed("Newer", None, Some("9780140328721"), 1).await;
    seed("Provider's", Some("9780306406157"), None, 2).await;
    seed("Beside it", None, Some("9780306406157"), 1).await;
    seed("No ISBN", None, None, 1).await;

    migrations::rest(&pool).await;

    assert_eq!(
        isbns_by_title(&pool).await,
        [
            row("Beside it", None),
            row("Newer", None),
            row("No ISBN", None),
            row("Older", Some("9780140328721")),
            row("Provider's", Some("9780306406157")),
        ]
    );
}

fn row(title: &str, isbn: Option<&str>) -> (String, Option<String>) {
    (title.to_string(), isbn.map(String::from))
}

async fn isbns_by_title(pool: &PgPool) -> Vec<(String, Option<String>)> {
    sqlx::query_as("SELECT title, isbn13 FROM editions ORDER BY title")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// What the release before that wrote while the one sharing manual Editions was
/// deploying is taken over the same way, and no longer goes with its creator.
#[sqlx::test(migrations = false)]
async fn the_catch_up_migration_takes_over_late_manual_editions(pool: PgPool) {
    migrations::before(&pool, "manual_editions_catch_up").await;
    let ann = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email, google_sub, role, created_at)
         VALUES ($1, 'ann@example.com', 'sub-ann', 'member', now())",
    )
    .bind(ann)
    .execute(&pool)
    .await
    .unwrap();
    // Title, the shared ISBN, the ISBN as the old release wrote it, age in days.
    for (title, shared, manual, days) in [
        ("Shared since", Some("9780306406157"), None, 3),
        ("Late, same ISBN", None, Some("9780306406157"), 1),
        ("Late, older", None, Some("9780140328721"), 2),
        ("Late, newer", None, Some("9780140328721"), 1),
    ] {
        sqlx::query(
            "INSERT INTO editions
                 (id, title, format, isbn13, manual_isbn13, source, created_by, created_at)
             VALUES (gen_random_uuid(), $1, 'physical', $2, $3, 'manual', $4,
                     now() - make_interval(days => $5))",
        )
        .bind(title)
        .bind(shared)
        .bind(manual)
        // The new release writes no creator, and only it writes the shared ISBN.
        .bind(manual.map(|_| ann))
        .bind(days)
        .execute(&pool)
        .await
        .unwrap();
    }

    migrations::rest(&pool).await;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(ann)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        isbns_by_title(&pool).await,
        [
            row("Late, newer", None),
            row("Late, older", Some("9780140328721")),
            row("Late, same ISBN", None),
            row("Shared since", Some("9780306406157")),
        ]
    );
}

// ---- GET /editions (search) ------------------------------------------------

async fn search_editions(u: &Users, bearer: Option<&str>, q: &str) -> (u16, Value) {
    let path = format!("/editions?q={q}");
    api(&u.app, "GET", &path, bearer, None).await
}

async fn found_titles(u: &Users, q: &str) -> Vec<String> {
    let (status, body) = search_editions(u, Some(&u.bob), q).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["more"], false);
    let editions = body["editions"].as_array().unwrap();
    editions
        .iter()
        .map(|e| e["title"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_search_finds_every_edition_whether_or_not_anyone_holds_it(pool: PgPool) {
    let u = users(pool).await;
    shared_edition(&u.pool, "9780306406157", "Émma").await;
    let manual = json!({
        "title": "Dune", "format": "physical", "authors": [{ "name": "Frank Herbert" }],
    });
    create_manual_edition(&u, &u.ann, manual).await;

    for (q, title) in [
        ("dun", "Dune"),
        ("HERBERT", "Dune"),
        ("emma", "Émma"),
        ("9780306406157", "Émma"),
        ("0-306-40615-2", "Émma"),
    ] {
        assert_eq!(found_titles(&u, q).await, [title], "{q}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn searching_editions_needs_a_login_and_blank_text_finds_nothing(pool: PgPool) {
    let u = users(pool).await;
    shared_edition(&u.pool, "9780140328721", "A Book").await;

    assert_eq!(search_editions(&u, None, "book").await.0, 401);
    for q in ["", "%20%20", "%3F%21", "zebra"] {
        let (status, body) = search_editions(&u, Some(&u.bob), q).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body, json!({ "editions": [], "more": false }), "{q}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_search_lists_50_editions_by_title_and_says_there_are_more(pool: PgPool) {
    let u = users(pool).await;
    // Added last title first.
    let titles: Vec<String> = (0..51).rev().map(|n| format!("Book {n:02}")).collect();
    for title in &titles[1..] {
        let body = json!({ "title": title, "format": "physical" });
        create_manual_edition(&u, &u.ann, body).await;
    }
    let listed = |answer: &Value| -> Vec<String> {
        let editions = answer["editions"].as_array().unwrap();
        editions
            .iter()
            .map(|e| e["title"].as_str().unwrap().to_owned())
            .collect()
    };
    let first_50: Vec<String> = (0..50).map(|n| format!("Book {n:02}")).collect();

    let (_, answer) = search_editions(&u, Some(&u.bob), "book").await;
    assert_eq!(listed(&answer), first_50);
    assert_eq!(answer["more"], false);

    let body = json!({ "title": titles[0], "format": "physical" });
    create_manual_edition(&u, &u.ann, body).await;
    let (_, answer) = search_editions(&u, Some(&u.bob), "book").await;
    assert_eq!(listed(&answer), first_50);
    assert_eq!(answer["more"], true);
}

// ---- Data from the BnF -------------------------------------------------------

/// Nothing writes either yet, so the rows are written as a later release will.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_from_the_bnf_is_read_with_its_retrieval_date(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = shared_edition(&pool, "9782070612758", "Le Petit Prince").await;
    sqlx::query("UPDATE editions SET source = 'bnf', bnf_retrieved_on = '2026-12-28'")
        .execute(&pool)
        .await
        .unwrap();
    let is_from_the_bnf = |edition: &Value| {
        assert_eq!(edition["source"], "bnf", "{edition}");
        assert_eq!(edition["bnf_retrieved_on"], "2026-12-28", "{edition}");
        assert_eq!(edition["is_manual"], false, "{edition}");
    };

    let path = format!("/editions/{id}");
    let (status, edition) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{edition}");
    is_from_the_bnf(&edition);

    let (status, answer) = search_editions(&u, Some(&u.ann), "prince").await;
    assert_eq!(status, 200, "{answer}");
    is_from_the_bnf(&answer["editions"][0]);

    let add = json!({ "edition_id": id, "ownership": "owned" });
    let (status, item) = api(&u.app, "POST", "/me/library/items", Some(&u.ann), Some(add)).await;
    assert_eq!(status, 201, "{item}");
    is_from_the_bnf(&item["edition"]);

    let scan = json!({ "isbn": "9782070612758" });
    let (status, found) = api(&u.app, "POST", "/editions/lookup", Some(&u.ann), Some(scan)).await;
    assert_eq!(status, 200, "{found}");
    assert_eq!(found["source"], "bnf", "{found}");
    is_from_the_bnf(&found["edition"]);
}

/// An Edition Open Library supplied may hold BnF data too.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_bnf_retrieval_date_does_not_depend_on_the_source(pool: PgPool) {
    let u = users(pool.clone()).await;
    let id = shared_edition(&pool, "9782070612758", "Le Petit Prince").await;
    let path = format!("/editions/{id}");
    let (_, before) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(
        before.get("bnf_retrieved_on"),
        Some(&json!(null)),
        "{before}"
    );

    sqlx::query("UPDATE editions SET bnf_retrieved_on = '2026-12-28'")
        .execute(&pool)
        .await
        .unwrap();
    let (_, after) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(after["source"], "open_library", "{after}");
    assert_eq!(after["bnf_retrieved_on"], "2026-12-28", "{after}");

    let unknown = "UPDATE editions SET source = $1";
    assert_eq!(
        refused_by(&pool, unknown, "amazon").await.as_deref(),
        Some("editions_source_check")
    );
}
