//! Readings: many per Library Item, and the Reading status derived from the
//! latest one.

mod support;

use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;

struct Users {
    app: TestApp,
    pool: PgPool,
    ann: String,
    bob: String,
}

async fn users(pool: PgPool) -> Users {
    let app = TestApp::new(pool.clone()).await;
    let ann = bearer_for(&app, "sub-ann", "ann@example.com", "member").await;
    let bob = bearer_for(&app, "sub-bob", "bob@example.com", "member").await;
    Users {
        app,
        pool,
        ann,
        bob,
    }
}

async fn add_item(u: &Users, bearer: &str, isbn: &str, ownership: &str) -> String {
    let edition = shared_edition_once(&u.pool, isbn).await;
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(bearer),
        Some(json!({ "edition_id": edition.to_string(), "ownership": ownership })),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    item["id"].as_str().unwrap().to_string()
}

/// The shared Edition for `isbn`, created on first use.
async fn shared_edition_once(pool: &PgPool, isbn: &str) -> uuid::Uuid {
    let existing: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM editions WHERE isbn13 = $1")
            .bind(isbn)
            .fetch_optional(pool)
            .await
            .unwrap();
    match existing {
        Some(id) => id,
        None => shared_edition(pool, isbn, "Book").await,
    }
}

const BOOK: &str = "9780140328721";

async fn log(u: &Users, bearer: Option<&str>, item: &str, body: Value) -> (u16, Value) {
    api(
        &u.app,
        "POST",
        &format!("/me/library/items/{item}/readings"),
        bearer,
        Some(body),
    )
    .await
}

async fn edit(
    u: &Users,
    bearer: Option<&str>,
    item: &str,
    reading: &str,
    body: Value,
) -> (u16, Value) {
    api(
        &u.app,
        "PATCH",
        &format!("/me/library/items/{item}/readings/{reading}"),
        bearer,
        Some(body),
    )
    .await
}

async fn status_of(u: &Users, bearer: &str, item: &str) -> String {
    let (status, list) = api(&u.app, "GET", "/me/library/items", Some(bearer), None).await;
    assert_eq!(status, 200);
    list.as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == item)
        .unwrap()["reading_status"]
        .as_str()
        .unwrap()
        .to_string()
}

// ---- POST / GET readings -----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_logs_readings_and_status_follows(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    assert_eq!(status_of(&u, &u.ann, &item).await, "not_started");

    // No finish date: in progress.
    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    assert_eq!(status, 201, "{r}");
    assert_eq!(r["started_on"], "2026-01-05");
    assert_eq!(r["finished_on"], json!(null));
    assert_eq!(r["outcome"], json!(null));
    assert_eq!(&r["id"].as_str().unwrap()[14..15], "7");
    assert_eq!(status_of(&u, &u.ann, &item).await, "reading");

    let (status, list) = api(
        &u.app,
        "GET",
        &format!("/me/library/items/{item}/readings"),
        Some(&u.ann),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], r["id"]);
}

fn path(item: &str) -> String {
    format!("/me/library/items/{item}/readings")
}

async fn expect_status(u: &Users, bearer: &str, item: &str, want: &str) {
    assert_eq!(status_of(u, bearer, item).await, want);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_finished_reading_makes_the_item_finished_and_abandoned_does_not(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05", "finished_on": "2026-01-20" }),
    )
    .await;
    assert_eq!(status, 201, "{r}");
    assert_eq!(r["outcome"], "finished", "outcome defaults to finished");
    expect_status(&u, &u.ann, &item, "finished").await;

    // Abandoned later: the latest Reading wins and abandoned is its own status.
    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-03-01", "finished_on": "2026-03-04", "outcome": "abandoned" }),
    )
    .await;
    assert_eq!(status, 201, "{r}");
    assert_eq!(r["outcome"], "abandoned");
    expect_status(&u, &u.ann, &item, "abandoned").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_re_read_in_progress_beats_an_older_finished_reading(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2025-01-01", "finished_on": "2025-02-01" }),
    )
    .await;
    expect_status(&u, &u.ann, &item, "finished").await;
    let (_, reread) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-06-01" }),
    )
    .await;
    expect_status(&u, &u.ann, &item, "reading").await;

    // A Reading logged afterwards about an older pass does not take over.
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2024-01-01", "finished_on": "2024-01-09" }),
    )
    .await;
    expect_status(&u, &u.ann, &item, "reading").await;

    // Newest first, in the same order that decides the status.
    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    let starts: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["started_on"].as_str().unwrap())
        .collect();
    assert_eq!(starts, ["2026-06-01", "2025-01-01", "2024-01-01"]);
    assert_eq!(list[0]["id"], reread["id"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_undated_reading_counts_as_the_newest(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2025-01-01", "finished_on": "2025-02-01" }),
    )
    .await;
    let (status, _) = log(&u, Some(&u.ann), &item, json!({})).await;
    assert_eq!(status, 201);
    expect_status(&u, &u.ann, &item, "reading").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn readings_with_the_same_start_go_by_creation_order(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-01", "finished_on": "2026-01-02" }),
    )
    .await;
    u.app.clock.advance(time::Duration::minutes(1));
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-01" }),
    )
    .await;
    expect_status(&u, &u.ann, &item, "reading").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_wishlist_item_accepts_readings(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "wishlist").await;
    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    assert_eq!(status, 201, "{r}");
    expect_status(&u, &u.ann, &item, "reading").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn invalid_readings_are_rejected(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    for bad in [
        json!({ "started_on": "yesterday" }),
        json!({ "started_on": "2026-13-01" }),
        json!({ "started_on": "2026-02-30" }),
        json!({ "started_on": "2026-W05-1" }),
        json!({ "finished_on": "2026-1-5" }),
        json!({ "started_on": "2026-02-01", "finished_on": "2026-01-01" }),
        json!({ "outcome": "finished" }),
        json!({ "finished_on": "2026-01-01", "outcome": "lost" }),
    ] {
        let (status, _) = log(&u, Some(&u.ann), &item, bad.clone()).await;
        assert_eq!(status, 422, "{bad}");
    }
    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    assert_eq!(list, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_reading_endpoints_require_login(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    let one = format!("{}/{}", path(&item), r["id"].as_str().unwrap());
    let list = path(&item);
    for (method, p, body) in [
        ("POST", list.as_str(), Some(json!({}))),
        ("GET", list.as_str(), None),
        ("PATCH", one.as_str(), Some(json!({ "started_on": null }))),
        ("DELETE", one.as_str(), None),
    ] {
        let (status, _) = api(&u.app, method, p, None, body).await;
        assert_eq!(status, 401, "{method} {p}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_item_gives_the_same_404_as_a_missing_one(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    let reading = r["id"].as_str().unwrap();
    let missing = uuid::Uuid::now_v7().to_string();
    let theirs = format!("{}/{reading}", path(&item));
    let none = format!("{}/{reading}", path(&missing));
    let (s1, p1) = log(&u, Some(&u.bob), &item, json!({})).await;
    let (s2, p2) = log(&u, Some(&u.bob), &missing, json!({})).await;
    assert_eq!((s1, s2), (404, 404));
    assert_eq!(p1["detail"], p2["detail"]);
    for (method, p, q, body) in [
        ("GET", path(&item), path(&missing), None),
        (
            "PATCH",
            theirs.clone(),
            none.clone(),
            Some(json!({ "started_on": "2020-01-01" })),
        ),
        ("DELETE", theirs.clone(), none.clone(), None),
    ] {
        let (s1, p1) = api(&u.app, method, &p, Some(&u.bob), body.clone()).await;
        let (s2, p2) = api(&u.app, method, &q, Some(&u.bob), body).await;
        assert_eq!((s1, s2), (404, 404), "{method}");
        assert_eq!(p1["detail"], p2["detail"], "{method}");
    }
    // Ann's reading is untouched.
    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["started_on"], "2026-01-05");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_cannot_be_reached_through_another_item(pool: PgPool) {
    let u = users(pool).await;
    let a = add_item(&u, &u.ann, BOOK, "owned").await;
    let b = add_item(&u, &u.ann, "9780306406157", "owned").await;
    let (_, r) = log(&u, Some(&u.ann), &a, json!({ "started_on": "2026-01-05" })).await;
    let wrong = format!("{}/{}", path(&b), r["id"].as_str().unwrap());
    let (status, _) = api(&u.app, "DELETE", &wrong, Some(&u.ann), None).await;
    assert_eq!(status, 404);
    let (status, _) = edit(&u, Some(&u.ann), &b, r["id"].as_str().unwrap(), json!({})).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_edits_a_reading_to_finish_or_abandon_it(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    let id = r["id"].as_str().unwrap();
    expect_status(&u, &u.ann, &item, "reading").await;

    let (status, got) = edit(
        &u,
        Some(&u.ann),
        &item,
        id,
        json!({ "finished_on": "2026-01-30" }),
    )
    .await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["outcome"], "finished");
    assert_eq!(got["started_on"], "2026-01-05", "absent fields stay");
    expect_status(&u, &u.ann, &item, "finished").await;

    let (_, got) = edit(
        &u,
        Some(&u.ann),
        &item,
        id,
        json!({ "outcome": "abandoned" }),
    )
    .await;
    assert_eq!(got["outcome"], "abandoned");
    expect_status(&u, &u.ann, &item, "abandoned").await;

    // Clearing the finish date of an abandoned Reading keeps it abandoned (DNF needs no date).
    let (_, got) = edit(&u, Some(&u.ann), &item, id, json!({ "finished_on": null })).await;
    assert_eq!(
        (got["finished_on"].clone(), got["outcome"].clone()),
        (json!(null), json!("abandoned"))
    );
    expect_status(&u, &u.ann, &item, "abandoned").await;

    // Clearing the outcome too puts it back in progress.
    let (_, got) = edit(&u, Some(&u.ann), &item, id, json!({ "outcome": null })).await;
    assert_eq!(got["outcome"], json!(null));
    expect_status(&u, &u.ann, &item, "reading").await;

    // Clearing the finish date of a finished Reading drops the outcome.
    edit(
        &u,
        Some(&u.ann),
        &item,
        id,
        json!({ "finished_on": "2026-02-01" }),
    )
    .await;
    let (_, got) = edit(&u, Some(&u.ann), &item, id, json!({ "finished_on": null })).await;
    assert_eq!(
        (got["finished_on"].clone(), got["outcome"].clone()),
        (json!(null), json!(null))
    );
    expect_status(&u, &u.ann, &item, "reading").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn invalid_reading_edits_are_rejected(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    let id = r["id"].as_str().unwrap();
    for bad in [
        json!({ "started_on": "nope" }),
        json!({ "finished_on": "2026-01-01" }),
        json!({ "outcome": "finished" }),
        json!({ "outcome": null, "finished_on": "2026-01-10", "started_on": "2026-02-01" }),
    ] {
        let (status, _) = edit(&u, Some(&u.ann), &item, id, bad.clone()).await;
        assert_eq!(status, 422, "{bad}");
    }
    expect_status(&u, &u.ann, &item, "reading").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn deleting_a_reading_recomputes_the_status_and_removing_the_item_removes_readings(
    pool: PgPool,
) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    let one = format!("{}/{}", path(&item), r["id"].as_str().unwrap());
    let (status, _) = api(&u.app, "DELETE", &one, Some(&u.ann), None).await;
    assert_eq!(status, 204);
    expect_status(&u, &u.ann, &item, "not_started").await;
    let (status, _) = api(&u.app, "DELETE", &one, Some(&u.ann), None).await;
    assert_eq!(status, 404);

    log(&u, Some(&u.ann), &item, json!({})).await;
    api(
        &u.app,
        "DELETE",
        &format!("/me/library/items/{item}"),
        Some(&u.ann),
        None,
    )
    .await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM readings")
        .fetch_one(&u.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewers_see_reading_status_but_never_notes_or_readings(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    api(
        &u.app,
        "PATCH",
        &format!("/me/library/items/{item}"),
        Some(&u.ann),
        Some(json!({ "notes": "secret thoughts" })),
    )
    .await;
    log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    api(
        &u.app,
        "PATCH",
        "/me/library",
        Some(&u.ann),
        Some(json!({ "visibility": "visible" })),
    )
    .await;
    let (_, lib) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let (status, view) = api(
        &u.app,
        "GET",
        &format!("/libraries/{}", lib["id"].as_str().unwrap()),
        Some(&u.bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["items"][0]["reading_status"], "reading");
    let text = view.to_string();
    assert!(
        !text.contains("notes") && !text.contains("secret thoughts"),
        "{text}"
    );
    assert!(
        !text.contains("2026-01-05"),
        "viewers get the status, not the Readings: {text}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_abandoned_reading_needs_no_finish_date(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (status, r) = log(&u, Some(&u.ann), &item, json!({ "outcome": "abandoned" })).await;
    assert_eq!(status, 201, "{r}");
    assert_eq!(r["finished_on"], json!(null));
    assert_eq!(r["outcome"], "abandoned");
    expect_status(&u, &u.ann, &item, "abandoned").await;

    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-04-01", "outcome": "abandoned" }),
    )
    .await;
    assert_eq!(status, 201, "{r}");
    expect_status(&u, &u.ann, &item, "abandoned").await;

    // A finished outcome still needs a finish date.
    let (status, _) = log(&u, Some(&u.ann), &item, json!({ "outcome": "finished" })).await;
    assert_eq!(status, 422);
}
