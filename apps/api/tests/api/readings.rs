//! Readings: many per Library Item, and the Reading status derived from the
//! latest one.

use crate::support::{migrations, *};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

async fn add_item(u: &Users, bearer: &str, isbn: &str, ownership: &str) -> String {
    let edition = shared_edition_once(&u.pool, isbn).await;
    add_to_library(u, bearer, edition, ownership).await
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
    let item = own_item(u, bearer, item).await;
    item["reading_status"].as_str().unwrap().to_string()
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
    let id: uuid::Uuid = r["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(id.get_version_num(), 7);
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
async fn an_open_reading_beats_any_finished_one(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (_, january) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-01-01" }),
    )
    .await;
    // Read through again, later, while the first pass stays open.
    let (_, june) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-06-01", "finished_on": "2026-06-09" }),
    )
    .await;
    expect_status(&u, &u.ann, &item, "reading").await;

    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    assert_eq!(list[0]["id"], january["id"]);
    assert_eq!(list[1]["id"], june["id"]);

    // Among two open ones, the most recently started is current.
    let (_, march) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "started_on": "2026-03-01" }),
    )
    .await;
    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    assert_eq!(list[0]["id"], march["id"]);
    assert_eq!(list[1]["id"], january["id"]);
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
async fn a_borrowed_items_reading_is_kept_when_its_ownership_changes(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "borrowed").await;
    let body = json!({ "started_on": "2026-01-05", "finished_on": "2026-01-20" });
    let (status, reading) = log(&u, Some(&u.ann), &item, body).await;
    assert_eq!(status, 201, "{reading}");
    expect_status(&u, &u.ann, &item, "finished").await;

    let item_path = format!("/me/library/items/{item}");
    for ownership in ["owned", "wishlist", "borrowed"] {
        let body = Some(json!({ "ownership": ownership }));
        let (status, got) = api(&u.app, "PATCH", &item_path, Some(&u.ann), body).await;
        assert_eq!(status, 200, "{got}");
        assert_eq!(got["reading_status"], "finished");
        let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
        assert_eq!(list, json!([reading]));
    }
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

    // Clearing the finish date puts it back in progress and drops the outcome.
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
async fn viewers_see_reading_status_and_notes_but_not_readings(pool: PgPool) {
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
    let (_, mine) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    let reading = mine[0]["id"].as_str().unwrap();
    log_progress(&u, &u.ann, &item, reading, 42, "2026-01-09").await;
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
    assert_eq!(view["items"][0]["notes"], "secret thoughts");
    assert_eq!(view["items"][0]["progress"]["position"], 42);
    assert!(
        !text.contains("2026-01-05"),
        "viewers get the status, not the Readings: {text}"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn simultaneous_edits_to_different_fields_both_survive(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    for _ in 0..15 {
        let (_, r) = log(&u, Some(&u.ann), &item, json!({})).await;
        let id = r["id"].as_str().unwrap();
        let start = json!({ "started_on": "2026-01-01" });
        let finish = json!({ "finished_on": "2026-02-01" });
        let (a, b) = tokio::join!(
            edit(&u, Some(&u.ann), &item, id, start),
            edit(&u, Some(&u.ann), &item, id, finish),
        );
        assert_eq!((a.0, b.0), (200, 200));
        let (_, now) = edit(&u, Some(&u.ann), &item, id, json!({})).await;
        assert_eq!(now["started_on"], "2026-01-01", "{now}");
        assert_eq!(now["finished_on"], "2026-02-01", "{now}");
    }
}

// ---- Starting a Reading with a position and the Length -------------------------

/// The page count of the Edition behind `item`, as Ann's item shows it.
async fn page_count_of(u: &Users, item: &str) -> Value {
    own_item(u, &u.ann, item).await["edition"]["page_count"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_starts_with_a_position_and_the_missing_length(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    // Already the 11th in Paris.
    u.app.clock.set(datetime!(2026-01-10 23:30 UTC));

    let body = json!({ "position": 50, "length": { "page_count": 200 } });
    let (status, r) = log(&u, Some(&u.ann), &item, body).await;

    assert_eq!(status, 201, "{r}");
    assert_eq!(
        r["progress"],
        json!({ "unit": "page", "position": 50, "on": "2026-01-11", "percent": 25 })
    );
    assert_eq!(page_count_of(&u, &item).await, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_length_someone_else_filled_wins(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let edition = shared_edition_once(&u.pool, BOOK).await;
    let path = format!("/editions/{edition}/length");
    let fill = json!({ "page_count": 300 });
    let (status, _) = api(&u.app, "POST", &path, Some(&u.bob), Some(fill)).await;
    assert_eq!(status, 200);

    // Past the 200 Ann sends, within the 300 stored: 83% of 300.
    let body = json!({ "position": 250, "length": { "page_count": 200 } });
    let (status, r) = log(&u, Some(&u.ann), &item, body).await;

    assert_eq!(status, 201, "{r}");
    assert_eq!(r["progress"]["percent"], 83);
    assert_eq!(page_count_of(&u, &item).await, 300);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_length_already_known_is_not_overwritten_by_a_reading(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({ "title": "Mine", "format": "ebook", "chapter_count": 10 });
    let (status, edition) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{edition}");
    let body = json!({ "edition_id": edition["id"], "ownership": "owned" });
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    let item = item["id"].as_str().unwrap();

    let body = json!({ "position": 5, "length": { "chapter_count": 20 } });
    let (status, r) = log(&u, Some(&u.ann), item, body).await;

    assert_eq!(status, 201, "{r}");
    assert_eq!(r["progress"]["unit"], "chapter");
    assert_eq!(r["progress"]["percent"], 40);
}

/// Neither a Reading nor a Length on Ann's `item`.
async fn assert_nothing_written(u: &Users, item: &str) {
    let (status, list) = api(&u.app, "GET", &path(item), Some(&u.ann), None).await;
    assert_eq!((status, list), (200, json!([])));
    assert_eq!(page_count_of(u, item).await, json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_refused_position_writes_neither_the_reading_nor_the_length(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    u.app.clock.set(datetime!(2026-01-10 12:00 UTC));
    let length = json!({ "page_count": 100 });
    for (body, code) in [
        (
            json!({ "position": 101, "length": length }),
            "progress_out_of_bounds",
        ),
        (
            json!({ "position": -1, "length": length }),
            "progress_out_of_bounds",
        ),
        // Today is before the day this Reading starts.
        (
            json!({ "position": 1, "length": length, "started_on": "2026-01-11" }),
            "entry_date_out_of_range",
        ),
        (
            json!({ "position": 1, "length": length, "finished_on": "2026-01-09" }),
            "validation",
        ),
        (json!({ "length": { "page_count": 0 } }), "validation"),
    ] {
        let (status, problem) = log(&u, Some(&u.ann), &item, body.clone()).await;
        assert_eq!(status, 422, "{body}: {problem}");
        assert_eq!(problem["code"], code, "{body}: {problem}");
        assert_nothing_written(&u, &item).await;
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_re_read_starts_with_no_position(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (status, first) = log(&u, Some(&u.ann), &item, json!({ "position": 12 })).await;
    assert_eq!(status, 201, "{first}");
    assert_eq!(first["progress"]["position"], 12);
    let one = first["id"].as_str().unwrap();
    let finish = json!({ "finished_on": "2026-02-01" });
    let (status, _) = edit(&u, Some(&u.ann), &item, one, finish).await;
    assert_eq!(status, 200);

    let (status, second) = log(&u, Some(&u.ann), &item, json!({})).await;

    assert_eq!(status, 201, "{second}");
    assert_eq!(second["progress"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_position_and_length_need_login_and_your_own_item(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let body = json!({ "position": 1, "length": { "page_count": 100 } });

    let (status, _) = log(&u, None, &item, body.clone()).await;
    assert_eq!(status, 401);
    let (status, _) = log(&u, Some(&u.bob), &item, body).await;
    assert_eq!(status, 404);
    assert_nothing_written(&u, &item).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn your_items_answer_their_current_reading(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let added = own_item(&u, &u.ann, &item).await;
    assert_eq!(added["reading_status"], "not_started");
    assert_eq!(added["current_reading"], json!(null));

    let open = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-01" })).await;
    // A finished Reading with newer dates does not replace the open one.
    create_reading(
        &u,
        &u.ann,
        &item,
        json!({ "started_on": "2026-06-01", "finished_on": "2026-06-09" }),
    )
    .await;
    assert_eq!(
        own_item(&u, &u.ann, &item).await["current_reading"],
        json!({ "id": open, "started_on": "2026-01-01", "finished_on": null, "outcome": null })
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn with_only_ended_readings_the_current_one_is_the_first_listed(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let finished = create_reading(&u, &u.ann, &item, json!({ "finished_on": "2026-02-01" })).await;
    let current = own_item(&u, &u.ann, &item).await;
    assert_eq!(current["reading_status"], "finished");
    assert_eq!(
        current["current_reading"],
        json!({ "id": finished, "started_on": null, "finished_on": "2026-02-01",
                "outcome": "finished" })
    );

    let abandoned = create_reading(
        &u,
        &u.ann,
        &item,
        json!({ "started_on": "2026-03-01", "finished_on": "2026-03-04", "outcome": "abandoned" }),
    )
    .await;
    // Every answer of the item carries it, a write's too.
    let url = format!("/me/library/items/{item}");
    let rating = Some(json!({ "rating": 4 }));
    let (status, patched) = api(&u.app, "PATCH", &url, Some(&u.ann), rating).await;
    assert_eq!(status, 200, "{patched}");
    let want = json!({ "id": abandoned, "started_on": "2026-03-01", "finished_on": "2026-03-04",
                       "outcome": "abandoned" });
    assert_eq!(patched["current_reading"], want);
    assert_eq!(patched["reading_status"], "abandoned");
    assert_eq!(patched["progress"], json!(null));
    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    assert_eq!(list[0]["id"], want["id"]);
}

// ---- Readings ended on an unknown date ----------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_can_be_recorded_as_ended_without_a_date(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    for (body, status_after) in [
        (json!({ "outcome": "finished" }), "finished"),
        (
            json!({ "started_on": "2026-01-01", "outcome": "abandoned" }),
            "abandoned",
        ),
    ] {
        let (status, r) = log(&u, Some(&u.ann), &item, body.clone()).await;
        assert_eq!(status, 201, "{r}");
        assert_eq!(r["finished_on"], json!(null));
        assert_eq!(r["outcome"], body["outcome"]);
        expect_status(&u, &u.ann, &item, status_after).await;
    }
    // Nobody is reading it, as the group sees it.
    let (status, reading_now) = api(&u.app, "GET", "/libraries/reading", Some(&u.bob), None).await;
    assert_eq!(status, 200, "{reading_now}");
    assert_eq!(reading_now, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_with_no_dates_ranks_after_dated_ones_and_an_open_one_first(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let dated = create_reading(&u, &u.ann, &item, json!({ "finished_on": "2001-02-03" })).await;
    let undated = create_reading(&u, &u.ann, &item, json!({ "outcome": "abandoned" })).await;
    expect_status(&u, &u.ann, &item, "finished").await;
    let open = create_reading(&u, &u.ann, &item, json!({})).await;
    expect_status(&u, &u.ann, &item, "reading").await;

    let (_, list) = api(&u.app, "GET", &path(&item), Some(&u.ann), None).await;
    let order: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(order, [open, dated, undated]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edit_ends_resumes_or_forgets_the_date_of_a_reading(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let id = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-05" })).await;
    // Each edit applies to what the one before it left.
    for (change, finished_on, outcome) in [
        // Open: a null outcome leaves it open, an outcome ends it undated.
        (json!({ "outcome": null }), None, None),
        (json!({ "outcome": "abandoned" }), None, Some("abandoned")),
        // Undated: left out stays ended, null outcome means finished.
        (
            json!({ "started_on": "2026-01-06" }),
            None,
            Some("abandoned"),
        ),
        (json!({ "outcome": null }), None, Some("finished")),
        // Null finish date alone resumes it, as does null for both.
        (json!({ "finished_on": null }), None, None),
        (
            json!({ "finished_on": "2026-02-01" }),
            Some("2026-02-01"),
            Some("finished"),
        ),
        // Null finish date with an outcome forgets the date.
        (
            json!({ "finished_on": null, "outcome": "finished" }),
            None,
            Some("finished"),
        ),
        (json!({ "finished_on": null, "outcome": null }), None, None),
    ] {
        let (status, r) = edit(&u, Some(&u.ann), &item, &id, change.clone()).await;
        assert_eq!(status, 200, "{change}: {r}");
        assert_eq!(r["finished_on"], json!(finished_on), "{change}");
        assert_eq!(r["outcome"], json!(outcome), "{change}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_ended_without_a_date_takes_no_position_or_new_entry(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let (status, r) = log(
        &u,
        Some(&u.ann),
        &item,
        json!({ "outcome": "finished", "position": 5 }),
    )
    .await;
    assert_eq!(status, 422, "{r}");

    let id = create_reading(&u, &u.ann, &item, json!({ "outcome": "finished" })).await;
    let entries = format!("{}/{id}/progress", path(&item));
    let body = Some(json!({ "position": 5 }));
    let (status, r) = api(&u.app, "POST", &entries, Some(&u.ann), body).await;
    assert_eq!(status, 409, "{r}");
    assert_eq!(r["code"], "reading_closed");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_entry_of_a_reading_ended_without_a_date_can_be_corrected_up_to_today(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let id = create_reading(&u, &u.ann, &item, json!({})).await;
    let entries = format!("{}/{id}/progress", path(&item));
    let body = Some(json!({ "position": 5 }));
    let (status, entry) = api(&u.app, "POST", &entries, Some(&u.ann), body).await;
    assert_eq!(status, 201, "{entry}");
    change_reading(&u, &u.ann, &item, &id, json!({ "outcome": "finished" })).await;

    let one = format!("{entries}/{}", entry["id"].as_str().unwrap());
    for (change, want) in [
        (json!({ "position": 7, "on": "2026-03-10" }), 200),
        (json!({ "on": "2026-03-11" }), 422),
    ] {
        let (status, body) = api(&u.app, "PATCH", &one, Some(&u.ann), Some(change)).await;
        assert_eq!(status, want, "{body}");
    }
    let (status, body) = api(&u.app, "DELETE", &one, Some(&u.ann), None).await;
    assert_eq!(status, 204, "{body}");
}

#[sqlx::test(migrations = false)]
async fn readings_keep_their_status_and_order_when_dates_may_be_unknown(pool: PgPool) {
    migrations::before(&pool, "readings_ended_without_a_date").await;
    let user = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, email, google_sub, role, created_at)
         VALUES ($1, 'a@example.com', 'sub-a', 'member', now())",
    )
    .bind(user)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO libraries (id, user_id, created_at) VALUES ($1, $2, now())")
        .bind(uuid::Uuid::now_v7())
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    // One item being re-read, one whose re-read was abandoned, ties included.
    let items = [
        (
            BOOK,
            vec![
                (Some("2025-01-01"), Some("2025-02-01"), Some("finished")),
                (None, None, None),
                (Some("2025-03-01"), None, None),
            ],
        ),
        (
            "9780441013593",
            vec![
                (None, Some("2024-02-01"), Some("finished")),
                (Some("2025-01-01"), Some("2025-02-01"), Some("finished")),
                (Some("2025-01-01"), Some("2025-03-01"), Some("abandoned")),
            ],
        ),
    ];
    for (isbn, readings) in items {
        let edition = shared_edition(&pool, isbn, "Book").await;
        let item = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO library_items
                 (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
             SELECT $1, l.id, l.user_id, $3, 'owned', now(), now()
             FROM libraries l WHERE l.user_id = $2",
        )
        .bind(item)
        .bind(user)
        .bind(edition)
        .execute(&pool)
        .await
        .unwrap();
        for (start, finish, outcome) in readings {
            sqlx::query(
                "INSERT INTO readings
                     (id, library_item_id, started_on, finished_on, outcome, created_at, updated_at)
                 VALUES ($1, $2, $3::date, $4::date, $5, now(), now())",
            )
            .bind(uuid::Uuid::now_v7())
            .bind(item)
            .bind(start)
            .bind(finish)
            .bind(outcome)
            .execute(&pool)
            .await
            .unwrap();
        }
    }
    let ranked = "SELECT k.id FROM reading_rank k ORDER BY k.library_item_id, k.rank";
    let status = "SELECT status FROM library_item_reading_status ORDER BY library_item_id";
    let order_before: Vec<uuid::Uuid> = sqlx::query_scalar(ranked).fetch_all(&pool).await.unwrap();
    let status_before: Vec<String> = sqlx::query_scalar(status).fetch_all(&pool).await.unwrap();
    assert_eq!(status_before, ["reading", "abandoned"]);

    migrations::rest(&pool).await;

    let order: Vec<uuid::Uuid> = sqlx::query_scalar(ranked).fetch_all(&pool).await.unwrap();
    assert_eq!(order, order_before);
    let after: Vec<String> = sqlx::query_scalar(status).fetch_all(&pool).await.unwrap();
    assert_eq!(after, status_before);
    assert_kept(&pool).await;
}

/// What each item keeps of its current Reading is what the Readings say.
async fn assert_kept(pool: &PgPool) {
    let wrong: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT i.id FROM library_items i
         JOIN library_item_reading_status s ON s.library_item_id = i.id
         WHERE (i.current_reading_id, i.reading_status)
               IS DISTINCT FROM (s.reading_id, s.status)",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(wrong, Vec::<uuid::Uuid>::new());
}

/// Whoever writes a Reading, as the previous release does with plain SQL.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_keeps_its_current_reading_through_every_write(pool: PgPool) {
    let u = users(pool.clone()).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let old = create_reading(&u, &u.ann, &item, json!({ "finished_on": "2026-01-09" })).await;
    assert_kept(&pool).await;
    assert_eq!(status_of(&u, &u.ann, &item).await, "finished");

    for write in [
        "INSERT INTO readings (id, library_item_id, created_at, updated_at)
         VALUES (gen_random_uuid(), $1::uuid, now(), now())",
        "UPDATE readings SET outcome = 'abandoned'
         WHERE library_item_id = $1::uuid AND outcome IS NULL",
        "DELETE FROM readings WHERE library_item_id = $1::uuid AND outcome = 'abandoned'",
    ] {
        sqlx::query(write).bind(&item).execute(&pool).await.unwrap();
        assert_kept(&pool).await;
    }
    let path = format!("/me/library/items/{item}/readings/{old}");
    let (status, _) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 204);
    assert_kept(&pool).await;
    assert_eq!(status_of(&u, &u.ann, &item).await, "not_started");
}

/// The item is taken before the Reading, as removing the item takes them.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_write_waits_for_its_item_without_holding_the_reading(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let id = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-05" })).await;
    let db = &u.app.db;
    let mut held = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM library_items WHERE id = $1::uuid FOR UPDATE")
        .bind(&item)
        .execute(&mut *held)
        .await
        .unwrap();

    let finish = edit(
        &u,
        Some(&u.ann),
        &item,
        &id,
        json!({ "finished_on": "2026-01-09" }),
    );
    let carry_on = async {
        until_blocked(db, "the finish").await;
        let free = sqlx::query("SELECT id FROM readings WHERE id = $1::uuid FOR UPDATE NOWAIT")
            .bind(&id)
            .fetch_one(db)
            .await;
        held.commit().await.unwrap();
        free
    };
    let ((status, body), free) = tokio::join!(finish, carry_on);

    assert!(free.is_ok(), "{free:?}");
    assert_eq!(status, 200, "{body}");
}
