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
    let (status, _) = add(&u, &u.ann, a, "borrowed").await;
    assert_eq!(status, 422);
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
