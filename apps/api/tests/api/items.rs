//! Library Items: adding, moving Wishlist to owned, rating, notes, removing.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn add(u: &Users, bearer: &str, edition: impl ToString, ownership: &str) -> (u16, Value) {
    api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(bearer),
        Some(json!({ "edition_id": edition.to_string(), "ownership": ownership })),
    )
    .await
}

async fn add_ok(u: &Users, bearer: &str, edition: impl ToString, ownership: &str) -> String {
    let (status, item) = add(u, bearer, edition, ownership).await;
    assert_eq!(status, 201, "{item}");
    item["id"].as_str().unwrap().to_string()
}

async fn patch(u: &Users, bearer: Option<&str>, item: &str, body: Value) -> (u16, Value) {
    api(
        &u.app,
        "PATCH",
        &format!("/me/library/items/{item}"),
        bearer,
        Some(body),
    )
    .await
}

// ---- POST /me/library/items --------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_adds_an_owned_item_and_a_wishlist_item(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Owned Book").await;
    let b = shared_edition(&pool, "9780306406157", "Wanted Book").await;
    let (status, item) = add(&u, &u.ann, a, "owned").await;
    assert_eq!(status, 201, "{item}");
    assert_eq!(item["ownership"], "owned");
    assert_eq!(item["rating"], json!(null));
    assert_eq!(item["notes"], json!(null));
    assert_eq!(item["edition"]["title"], "Owned Book");
    assert_eq!(item["tags"], json!([]));
    let id: uuid::Uuid = item["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(id.get_version_num(), 7);
    add_ok(&u, &u.ann, b, "wishlist").await;
    let (status, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(status, 200);
    let titles: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["edition"]["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Owned Book", "Wanted Book"]);
    assert_eq!(list[1]["ownership"], "wishlist");
    // Bob's Library is untouched.
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.bob), None).await;
    assert_eq!(list, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn adding_the_same_edition_twice_is_a_conflict(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    add_ok(&u, &u.ann, a, "owned").await;
    let (status, problem) = add(&u, &u.ann, a, "wishlist").await;
    assert_eq!(status, 409);
    assert_eq!(problem["code"], "conflict");
    // Another User can still add it.
    add_ok(&u, &u.bob, a, "owned").await;
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_collectors_and_a_standard_edition_coexist(pool: PgPool) {
    let u = users(pool.clone()).await;
    let standard = shared_edition(&pool, "9780140328721", "Book").await;
    let collectors = shared_edition(&pool, "9780306406157", "Book (Collector's)").await;
    add_ok(&u, &u.ann, standard, "owned").await;
    add_ok(&u, &u.ann, collectors, "owned").await;
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn adding_needs_an_edition_you_can_see(pool: PgPool) {
    let u = users(pool.clone()).await;
    let (_, mine) = api(
        &u.app,
        "POST",
        "/editions",
        Some(&u.ann),
        Some(json!({ "title": "Mine", "format": "ebook" })),
    )
    .await;
    let mine = mine["id"].as_str().unwrap();
    add_ok(&u, &u.ann, mine, "owned").await;
    // Bob cannot use Ann's manual Edition, and cannot tell it exists.
    let (status, a) = add(&u, &u.bob, mine, "owned").await;
    let (status2, b) = add(&u, &u.bob, uuid::Uuid::now_v7(), "owned").await;
    assert_eq!((status, status2), (404, 404));
    assert_eq!(a["detail"], b["detail"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_ownership_is_rejected(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let (status, _) = add(&u, &u.ann, a, "lent").await;
    assert_eq!(status, 422);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn borrowed_cannot_be_written_yet(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let b = shared_edition(&pool, "9780306406157", "Other").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let added = add(&u, &u.ann, b, "borrowed").await;
    let body = json!({ "ownership": "borrowed", "rating": 4 });
    let updated = patch(&u, Some(&u.ann), &item, body).await;
    for (status, problem) in [added, updated] {
        assert_eq!(status, 422, "{problem}");
        assert_eq!(problem["code"], "validation", "{problem}");
        let detail = problem["detail"].as_str().unwrap();
        assert!(detail.contains("ownership"), "{problem}");
    }
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["ownership"], "owned");
    assert_eq!(list[0]["rating"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_item_endpoints_require_login(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let body = || Some(json!({ "edition_id": a.to_string(), "ownership": "owned" }));
    let own = format!("/me/library/items/{item}");
    for (method, path, body) in [
        ("POST", "/me/library/items", body()),
        ("GET", "/me/library/items", None),
        ("PATCH", own.as_str(), Some(json!({ "rating": 5 }))),
        ("DELETE", own.as_str(), None),
    ] {
        let (status, _) = api(&u.app, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

/// The next release stores `borrowed`; this one must already decode it (the
/// CHECK still refuses it, so the test drops it).
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrowed_row_is_decoded_for_its_owner_and_a_viewer(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    sqlx::query("ALTER TABLE library_items DROP CONSTRAINT library_items_ownership_check")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE library_items SET ownership = 'borrowed' WHERE id = $1")
        .bind(item.parse::<uuid::Uuid>().unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let (status, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list[0]["ownership"], "borrowed");
    let visible = Some(json!({ "visibility": "visible" }));
    let (status, library) = api(&u.app, "PATCH", "/me/library", Some(&u.ann), visible).await;
    assert_eq!(status, 200, "{library}");
    let path = format!("/libraries/{}", library["id"].as_str().unwrap());
    let (status, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(view["items"][0]["ownership"], "borrowed");
}

// ---- PATCH /me/library/items/{id} --------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_misspelled_field_is_refused_not_ignored(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let (status, body) = patch(&u, Some(&u.ann), &item, json!({ "ratting": 4 })).await;
    assert_eq!(status, 422, "{body}");
    let (_, got) = patch(&u, Some(&u.ann), &item, json!({})).await;
    assert_eq!(got["rating"], json!(null), "nothing changed");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_moves_wishlist_to_owned_rates_and_takes_notes(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "wishlist").await;
    let (status, got) = patch(&u, Some(&u.ann), &item, json!({ "ownership": "owned" })).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["ownership"], "owned");
    let (_, got) = patch(
        &u,
        Some(&u.ann),
        &item,
        json!({ "rating": 4, "notes": "Loved the ending" }),
    )
    .await;
    assert_eq!(
        (got["rating"].clone(), got["notes"].clone()),
        (json!(4), json!("Loved the ending"))
    );
    // Absent fields stay, null clears.
    let (_, got) = patch(&u, Some(&u.ann), &item, json!({ "rating": null })).await;
    assert_eq!(got["rating"], json!(null));
    assert_eq!(got["notes"], "Loved the ending");
    assert_eq!(got["ownership"], "owned");
    let (_, got) = patch(&u, Some(&u.ann), &item, json!({ "notes": null })).await;
    assert_eq!(got["notes"], json!(null));
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list[0]["rating"], json!(null));
    assert_eq!(list[0]["ownership"], "owned");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn invalid_item_updates_are_rejected(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    for bad in [
        json!({ "rating": 0 }),
        json!({ "rating": 6 }),
        json!({ "rating": -1 }),
        json!({ "ownership": "lent" }),
        json!({ "ownership": null }),
        json!({ "notes": "x".repeat(20_001) }),
    ] {
        let (status, _) = patch(&u, Some(&u.ann), &item, bad.clone()).await;
        assert_eq!(status, 422, "{bad}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_item_cannot_be_changed_or_removed(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let missing = uuid::Uuid::now_v7().to_string();
    let (s1, p1) = patch(&u, Some(&u.bob), &item, json!({ "rating": 1 })).await;
    let (s2, p2) = patch(&u, Some(&u.bob), &missing, json!({ "rating": 1 })).await;
    assert_eq!((s1, s2), (404, 404));
    assert_eq!(p1["detail"], p2["detail"]);
    let (status, _) = api(
        &u.app,
        "DELETE",
        &format!("/me/library/items/{item}"),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(status, 404);
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["rating"], json!(null));
}

// ---- DELETE /me/library/items/{id} -------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_removes_an_item_and_may_add_it_again(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let path = format!("/me/library/items/{item}");
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 204);
    let (_, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(list, json!([]));
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 404);
    add_ok(&u, &u.ann, a, "wishlist").await;
    // The Edition itself stays.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM editions")
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

// ---- The owner on the row (migration library_items_owner) --------------------

/// Seed a User, their Library and a shared Edition with plain SQL, as any
/// release would. Returns (user, library, edition).
async fn seed_owner(pool: &PgPool, n: u8) -> (uuid::Uuid, uuid::Uuid, uuid::Uuid) {
    let (user, library, edition) = (
        uuid::Uuid::now_v7(),
        uuid::Uuid::now_v7(),
        uuid::Uuid::now_v7(),
    );
    sqlx::query(
        "INSERT INTO users (id, email, google_sub, role, created_at)
         VALUES ($1, $2, $3, 'member', now())",
    )
    .bind(user)
    .bind(format!("owner{n}@example.com"))
    .bind(format!("sub-owner-{n}"))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO libraries (id, user_id, visibility, created_at)
         VALUES ($1, $2, 'private', now())",
    )
    .bind(library)
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO editions (id, title, source, created_at, updated_at) VALUES ($1, 'T', 'open_library', now(), now())")
        .bind(edition)
        .execute(pool)
        .await
        .unwrap();
    (user, library, edition)
}

/// An INSERT from before the owner column existed: no `user_id`.
async fn insert_item_without_owner(
    pool: &PgPool,
    library: uuid::Uuid,
    edition: uuid::Uuid,
) -> uuid::Uuid {
    let id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO library_items (id, library_id, edition_id, ownership, created_at, updated_at)
         VALUES ($1, $2, $3, 'owned', now(), now())",
    )
    .bind(id)
    .bind(library)
    .bind(edition)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn owner_of(pool: &PgPool, item: uuid::Uuid) -> Option<uuid::Uuid> {
    sqlx::query_scalar("SELECT user_id FROM library_items WHERE id = $1")
        .bind(item)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn the_migration_gives_existing_items_their_owner(pool: PgPool) {
    migrations::before(&pool, "library_items_owner").await;
    let (user, library, edition) = seed_owner(&pool, 1).await;
    let item = insert_item_without_owner(&pool, library, edition).await;
    migrations::rest(&pool).await;
    assert_eq!(owner_of(&pool, item).await, Some(user));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_must_name_its_owner(pool: PgPool) {
    let (_, library, edition) = seed_owner(&pool, 1).await;
    let err = sqlx::query(
        "INSERT INTO library_items (id, library_id, edition_id, ownership, created_at, updated_at)
         VALUES ($1, $2, $3, 'owned', now(), now())",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(library)
    .bind(edition)
    .execute(&pool)
    .await
    .unwrap_err();
    let code = err
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .unwrap();
    assert_eq!(code, "23502", "expected a not-null violation, got {err}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_cannot_name_an_owner_other_than_its_librarys(pool: PgPool) {
    let (_, library, edition) = seed_owner(&pool, 1).await;
    let (stranger, _, _) = seed_owner(&pool, 2).await;
    let err = sqlx::query(
        "INSERT INTO library_items
             (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 'owned', now(), now())",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(library)
    .bind(stranger)
    .bind(edition)
    .execute(&pool)
    .await
    .unwrap_err();
    let code = err
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .unwrap();
    assert_eq!(code, "23503", "expected a foreign key violation, got {err}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_longest_notes_fit_the_database_and_no_longer_ones(pool: PgPool) {
    let u = users(pool.clone()).await;
    let a = shared_edition(&pool, "9780140328721", "Book").await;
    let item = add_ok(&u, &u.ann, a, "owned").await;
    let body = json!({ "notes": "é".repeat(20_000) });
    let (status, got) = patch(&u, Some(&u.ann), &item, body).await;
    assert_eq!(status, 200, "{got}");
    let sql = "UPDATE library_items SET notes = $1";
    assert_eq!(
        refused_by(&pool, sql, &"é".repeat(20_001)).await.as_deref(),
        Some("library_items_notes_length")
    );
}

// ---- Progress on items -------------------------------------------------------

/// Ann's new item, of a manual Edition of 200 pages.
async fn paged_item(u: &Users, title: &str) -> String {
    let (status, edition) = api(
        &u.app,
        "POST",
        "/editions",
        Some(&u.ann),
        Some(json!({ "title": title, "format": "physical", "page_count": 200 })),
    )
    .await;
    assert_eq!(status, 201, "{edition}");
    add_ok(u, &u.ann, edition["id"].as_str().unwrap(), "owned").await
}

/// Start a Reading on Ann's item, with `position` logged on it when given.
async fn start_reading(u: &Users, item: &str, started_on: &str, position: Option<i32>) -> String {
    let path = format!("/me/library/items/{item}/readings");
    let body = Some(json!({ "started_on": started_on }));
    let (status, reading) = api(&u.app, "POST", &path, Some(&u.ann), body).await;
    assert_eq!(status, 201, "{reading}");
    let reading = reading["id"].as_str().unwrap().to_string();
    if let Some(position) = position {
        let path = format!("{path}/{reading}/progress");
        let body = Some(json!({ "position": position, "on": started_on }));
        let (status, entry) = api(&u.app, "POST", &path, Some(&u.ann), body).await;
        assert_eq!(status, 201, "{entry}");
    }
    reading
}

async fn close_reading(u: &Users, item: &str, reading: &str, outcome: &str) {
    let path = format!("/me/library/items/{item}/readings/{reading}");
    let body = Some(json!({ "finished_on": "2026-02-01", "outcome": outcome }));
    let (status, reading) = api(&u.app, "PATCH", &path, Some(&u.ann), body).await;
    assert_eq!(status, 200, "{reading}");
}

/// Each listed item's `progress`, by Edition title.
fn progress_by_title(items: &Value) -> std::collections::BTreeMap<String, Value> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            let title = i["edition"]["title"].as_str().unwrap().to_string();
            (title, i.get("progress").expect("a progress field").clone())
        })
        .collect()
}

fn page(position: i32, on: &str, percent: i32) -> Value {
    json!({ "unit": "page", "position": position, "on": on, "percent": percent })
}

/// Ann's Library with one item in each state; only "Reading" and "Also
/// reading" have a current position.
async fn library_in_every_state(u: &Users) {
    let reading = paged_item(u, "Reading").await;
    start_reading(u, &reading, "2026-01-05", Some(50)).await;
    let also = paged_item(u, "Also reading").await;
    start_reading(u, &also, "2026-01-06", Some(120)).await;
    for (title, outcome) in [("Finished", "finished"), ("Abandoned", "abandoned")] {
        let item = paged_item(u, title).await;
        let closed = start_reading(u, &item, "2026-01-05", Some(80)).await;
        close_reading(u, &item, &closed, outcome).await;
    }
    paged_item(u, "Not started").await;
    let unlogged = paged_item(u, "No entry").await;
    start_reading(u, &unlogged, "2026-01-05", None).await;
    // A re-read starts from nothing, not from the first pass's position.
    let reread = paged_item(u, "Re-read").await;
    let first = start_reading(u, &reread, "2026-01-05", Some(200)).await;
    close_reading(u, &reread, &first, "finished").await;
    start_reading(u, &reread, "2026-03-01", None).await;
    // Only the latest Reading counts, even with an older one left open.
    let older = paged_item(u, "Older open").await;
    start_reading(u, &older, "2026-01-05", Some(30)).await;
    let latest = start_reading(u, &older, "2026-01-10", None).await;
    close_reading(u, &older, &latest, "finished").await;
}

fn expected_progress() -> std::collections::BTreeMap<String, Value> {
    [
        ("Reading", page(50, "2026-01-05", 25)),
        ("Also reading", page(120, "2026-01-06", 60)),
        ("Finished", Value::Null),
        ("Abandoned", Value::Null),
        ("Not started", Value::Null),
        ("No entry", Value::Null),
        ("Re-read", Value::Null),
        ("Older open", Value::Null),
    ]
    .map(|(title, progress)| (title.to_string(), progress))
    .into()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn your_items_being_read_show_where_you_stand(pool: PgPool) {
    let u = users(pool).await;
    library_in_every_state(&u).await;
    let (status, list) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(progress_by_title(&list), expected_progress());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_visible_library_shows_the_current_position_and_a_private_one_nothing(pool: PgPool) {
    let u = users(pool).await;
    library_in_every_state(&u).await;
    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let path = format!("/libraries/{}", library["id"].as_str().unwrap());

    let (status, private) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    let unknown = format!("/libraries/{}", uuid::Uuid::now_v7());
    let (_, missing) = api(&u.app, "GET", &unknown, Some(&u.bob), None).await;
    assert_eq!(status, 404);
    assert_eq!(private["detail"], missing["detail"]);
    assert!(private.get("items").is_none(), "{private}");

    let body = Some(json!({ "visibility": "visible" }));
    let (status, _) = api(&u.app, "PATCH", "/me/library", Some(&u.ann), body).await;
    assert_eq!(status, 200);
    let (status, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(progress_by_title(&view["items"]), expected_progress());
}
