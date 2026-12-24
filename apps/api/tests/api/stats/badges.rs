//! Badges and the Streak.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

const OWN: &str = "/me/library/badges";

/// The cast, on a day when "today" in Paris is 2026-03-10.
async fn cast(pool: PgPool) -> Users {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    u
}

/// A Library Item of a new Edition in the Library of `bearer`.
async fn item(u: &Users, bearer: &str) -> String {
    let body = json!({ "title": "Book", "format": "physical", "page_count": 300 });
    let (status, edition) = api(&u.app, "POST", "/editions", Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{edition}");
    let body = json!({ "edition_id": edition["id"], "ownership": "owned" });
    let (status, item) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(bearer),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{item}");
    item["id"].as_str().unwrap().to_string()
}

async fn reading(u: &Users, bearer: &str, item: &str, body: Value) -> String {
    let path = format!("/me/library/items/{item}/readings");
    let (status, reading) = api(&u.app, "POST", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{reading}");
    reading["id"].as_str().unwrap().to_string()
}

async fn entry(u: &Users, bearer: &str, item: &str, reading: &str, on: &str) {
    let path = format!("/me/library/items/{item}/readings/{reading}/progress");
    let body = json!({ "position": 10, "on": on });
    let (status, entry) = api(&u.app, "POST", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{entry}");
}

async fn streak(u: &Users, bearer: &str, path: &str) -> Value {
    let (status, badges) = api(&u.app, "GET", path, Some(bearer), None).await;
    assert_eq!(status, 200, "{badges}");
    badges["streak"].clone()
}

fn counts(current: u32, longest: u32) -> Value {
    json!({ "current": current, "longest": longest })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn entry_start_and_finish_days_all_count(pool: PgPool) {
    let u = cast(pool).await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(0, 0));
    let book = item(&u, &u.ann).await;

    let first = reading(&u, &u.ann, &book, json!({ "started_on": "2026-03-07" })).await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(0, 1));

    entry(&u, &u.ann, &book, &first, "2026-03-08").await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(0, 2));

    let finished = json!({ "finished_on": "2026-03-09" });
    reading(&u, &u.ann, &book, finished).await;
    // Alive through yesterday.
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(3, 3));

    let abandoned = json!({ "finished_on": "2026-03-10", "outcome": "abandoned" });
    reading(&u, &u.ann, &book, abandoned).await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(4, 4));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_backdated_entry_repairs_the_streak(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann).await;
    let id = reading(&u, &u.ann, &book, json!({ "started_on": "2026-03-07" })).await;
    entry(&u, &u.ann, &book, &id, "2026-03-09").await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(1, 1));

    entry(&u, &u.ann, &book, &id, "2026-03-08").await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(3, 3));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn days_after_today_are_ignored(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann).await;
    reading(&u, &u.ann, &book, json!({ "started_on": "2026-03-10" })).await;
    let ahead = json!({ "started_on": "2026-03-11", "finished_on": "2026-03-12" });
    reading(&u, &u.ann, &book, ahead).await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(1, 1));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn today_is_the_paris_date(pool: PgPool) {
    let u = cast(pool).await;
    u.app.clock.set(datetime!(2026-03-10 23:30 UTC));
    let book = item(&u, &u.ann).await;
    // Already today in Paris, though still tomorrow in UTC.
    reading(&u, &u.ann, &book, json!({ "started_on": "2026-03-11" })).await;
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(1, 1));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_visible_librarys_streak_is_seen_by_others(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann).await;
    reading(&u, &u.ann, &book, json!({ "started_on": "2026-03-10" })).await;
    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let viewed = format!("/libraries/{}/badges", library["id"].as_str().unwrap());

    // The owner reads their own private Library on both routes.
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(1, 1));
    assert_eq!(streak(&u, &u.ann, &viewed).await, counts(1, 1));
    // Someone else's own Streak owes nothing to Ann's history.
    assert_eq!(streak(&u, &u.bob, OWN).await, counts(0, 0));

    let unknown = format!("/libraries/{}/badges", uuid::Uuid::now_v7());
    for bearer in [&u.bob, &u.admin] {
        let (status, mut private) = api(&u.app, "GET", &viewed, Some(bearer), None).await;
        assert_eq!(status, 404, "{private}");
        let (status, mut missing) = api(&u.app, "GET", &unknown, Some(bearer), None).await;
        assert_eq!(status, 404, "{missing}");
        private.as_object_mut().unwrap().remove("request_id");
        missing.as_object_mut().unwrap().remove("request_id");
        assert_eq!(private, missing);
    }

    let body = json!({ "visibility": "visible" });
    let (status, _) = api(&u.app, "PATCH", "/me/library", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200);
    assert_eq!(streak(&u, &u.bob, &viewed).await, counts(1, 1));

    for path in [OWN, viewed.as_str()] {
        let (status, _) = api(&u.app, "GET", path, None, None).await;
        assert_eq!(status, 401, "{path}");
    }
}
