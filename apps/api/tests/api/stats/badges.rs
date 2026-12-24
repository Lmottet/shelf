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
    item_of(u, bearer, "physical", 300).await
}

async fn item_of(u: &Users, bearer: &str, format: &str, page_count: u32) -> String {
    let body = json!({ "title": "Book", "format": format, "page_count": page_count });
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
async fn others_see_the_streak_of_a_visible_library(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann).await;
    reading(&u, &u.ann, &book, json!({ "finished_on": "2026-03-10" })).await;
    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let viewed = format!("/libraries/{}/badges", library["id"].as_str().unwrap());

    // The owner reads their own private Library on both routes.
    assert_eq!(streak(&u, &u.ann, OWN).await, counts(1, 1));
    assert_eq!(streak(&u, &u.ann, &viewed).await, counts(1, 1));
    let owners = badges(&u, &u.ann).await;
    assert_eq!(owners, json!([badge("books_finished_1", "2026-03-10")]));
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
    let (status, seen) = api(&u.app, "GET", &viewed, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["badges"], owners);

    for path in [OWN, viewed.as_str()] {
        let (status, _) = api(&u.app, "GET", path, None, None).await;
        assert_eq!(status, 401, "{path}");
    }
}

async fn badges(u: &Users, bearer: &str) -> Value {
    let (status, body) = api(&u.app, "GET", OWN, Some(bearer), None).await;
    assert_eq!(status, 200, "{body}");
    body["badges"].clone()
}

fn badge(key: &str, earned_on: &str) -> Value {
    json!({ "key": key, "earned_on": earned_on, "year": null })
}

fn goal_badge(year: i32, earned_on: &str) -> Value {
    json!({ "key": "reading_goal_reached", "earned_on": earned_on, "year": year })
}

async fn finish(u: &Users, bearer: &str, item: &str, on: &str) -> String {
    reading(u, bearer, item, json!({ "finished_on": on })).await
}

async fn goal(u: &Users, bearer: &str, year: i32, unit: &str, target: u32) {
    let path = format!("/me/reading-goals/{year}");
    let body = json!({ "unit": unit, "target": target });
    let (status, goal) = api(&u.app, "PUT", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{goal}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn finished_books_and_a_week_of_reading_earn_their_badges(pool: PgPool) {
    let u = cast(pool).await;
    assert_eq!(badges(&u, &u.ann).await, json!([]));
    let dropped = item(&u, &u.ann).await;
    let abandoned = json!({ "finished_on": "2025-06-01", "outcome": "abandoned" });
    reading(&u, &u.ann, &dropped, abandoned).await;
    assert_eq!(badges(&u, &u.ann).await, json!([]));

    for day in 1..=10 {
        let book = item(&u, &u.ann).await;
        finish(&u, &u.ann, &book, &format!("2026-01-{day:02}")).await;
    }
    assert_eq!(
        badges(&u, &u.ann).await,
        json!([
            badge("books_finished_1", "2026-01-01"),
            badge("streak_7", "2026-01-07"),
            badge("books_finished_10", "2026-01-10"),
        ])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_year_that_reached_its_goal_has_a_badge(pool: PgPool) {
    let u = cast(pool).await;
    goal(&u, &u.ann, 2024, "books", 1).await;
    goal(&u, &u.ann, 2025, "pages", 500).await;
    goal(&u, &u.ann, 2026, "books", 5).await;
    for on in ["2024-05-01", "2025-02-01", "2025-04-01", "2026-02-01"] {
        let book = item(&u, &u.ann).await;
        finish(&u, &u.ann, &book, on).await;
    }
    assert_eq!(
        badges(&u, &u.ann).await,
        json!([
            badge("books_finished_1", "2024-05-01"),
            goal_badge(2024, "2024-05-01"),
            goal_badge(2025, "2025-04-01"),
        ])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_format_and_a_long_book_earn_badges_until_deleted(pool: PgPool) {
    let u = cast(pool).await;
    let paper = item_of(&u, &u.ann, "physical", 799).await;
    finish(&u, &u.ann, &paper, "2026-01-01").await;
    let ebook = item_of(&u, &u.ann, "ebook", 800).await;
    finish(&u, &u.ann, &ebook, "2026-01-03").await;
    let first = badge("books_finished_1", "2026-01-01");
    let long = badge("long_book", "2026-01-03");
    assert_eq!(badges(&u, &u.ann).await, json!([first, long]));

    let audio = item_of(&u, &u.ann, "audio", 100).await;
    let heard = finish(&u, &u.ann, &audio, "2026-01-05").await;
    let all = badge("all_formats", "2026-01-05");
    assert_eq!(badges(&u, &u.ann).await, json!([first, long, all]));

    let path = format!("/me/library/items/{audio}/readings/{heard}");
    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.ann), None).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(badges(&u, &u.ann).await, json!([first, long]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reread_is_of_the_same_library_item(pool: PgPool) {
    let u = cast(pool).await;
    // Two Editions of one book are two Library Items.
    let paper = item(&u, &u.ann).await;
    finish(&u, &u.ann, &paper, "2026-01-01").await;
    let other = item_of(&u, &u.ann, "physical", 300).await;
    finish(&u, &u.ann, &other, "2026-01-03").await;
    let first = badge("books_finished_1", "2026-01-01");
    assert_eq!(badges(&u, &u.ann).await, json!([first]));

    finish(&u, &u.ann, &paper, "2026-02-01").await;
    let again = badge("first_reread", "2026-02-01");
    assert_eq!(badges(&u, &u.ann).await, json!([first, again]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_first_quote_is_dated_in_paris(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann).await;
    let path = format!("/me/library/items/{book}/quotes");
    for at in [
        datetime!(2026-01-15 23:30 UTC),
        datetime!(2026-02-20 12:00 UTC),
    ] {
        u.app.clock.set(at);
        let body = json!({ "text": "So it goes." });
        let (status, quote) = api(&u.app, "POST", &path, Some(&u.ann), Some(body)).await;
        assert_eq!(status, 201, "{quote}");
    }
    assert_eq!(
        badges(&u, &u.ann).await,
        json!([badge("first_quote", "2026-01-16")])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn pages_badges_are_dated_when_the_total_crosses(pool: PgPool) {
    let u = cast(pool).await;
    for on in ["2026-01-01", "2026-01-20"] {
        let book = item_of(&u, &u.ann, "physical", 6000).await;
        finish(&u, &u.ann, &book, on).await;
    }
    assert_eq!(
        badges(&u, &u.ann).await,
        json!([
            badge("books_finished_1", "2026-01-01"),
            badge("long_book", "2026-01-01"),
            badge("pages_10000", "2026-01-20"),
        ])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn nothing_dated_after_today_earns_a_badge(pool: PgPool) {
    let u = cast(pool).await;
    goal(&u, &u.ann, 2026, "books", 1).await;
    let book = item_of(&u, &u.ann, "physical", 20_000).await;
    finish(&u, &u.ann, &book, "2026-03-11").await;
    // Stats count it in the year it names.
    let path = "/me/library/stats?year=2026";
    let (status, stats) = api(&u.app, "GET", path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{stats}");
    assert_eq!(stats["goal"]["reached_on"], "2026-03-11");
    assert_eq!(badges(&u, &u.ann).await, json!([]));
}
