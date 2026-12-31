//! The stats routes.

use super::*;
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const OWN: &str = "/me/library/stats";

async fn abandoned(u: &Users, bearer: &str, item: &str, on: &str) {
    let body = json!({ "finished_on": on, "outcome": "abandoned" });
    create_reading(u, bearer, item, body).await;
}

async fn stats(u: &Users, bearer: &str, path: &str) -> Value {
    let (status, body) = api(&u.app, "GET", path, Some(bearer), None).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// `books_finished` of each of the 12 monthly rows.
fn monthly(stats: &Value) -> Vec<i64> {
    let rows = stats["months"].as_array().expect("monthly rows");
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["month"], i + 1);
        assert_eq!(row["pages_read"], 0);
    }
    rows.iter()
        .map(|r| r["books_finished"].as_i64().unwrap())
        .collect()
}

fn formats(physical: i64, ebook: i64, audio: i64) -> Value {
    json!([
        { "format": "physical", "books_finished": physical },
        { "format": "ebook", "books_finished": ebook },
        { "format": "audio", "books_finished": audio },
    ])
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn books_count_in_the_year_and_month_they_were_finished(pool: PgPool) {
    let u = users(pool).await;
    let paper = item(&u, &u.ann, "physical", "owned").await;
    let wanted = item(&u, &u.ann, "ebook", "wishlist").await;
    // Started in December, finished in January: January's.
    create_reading(
        &u,
        &u.ann,
        &paper,
        json!({ "started_on": "2025-12-20", "finished_on": "2026-01-03" }),
    )
    .await;
    finished(&u, &u.ann, &paper, "2026-03-31").await; // a re-read
    finished(&u, &u.ann, &wanted, "2026-03-01").await;
    finished(&u, &u.ann, &wanted, "2025-12-31").await;
    abandoned(&u, &u.ann, &paper, "2026-05-05").await;
    abandoned(&u, &u.ann, &paper, "2024-05-05").await;
    create_reading(&u, &u.ann, &paper, json!({ "started_on": "2026-06-01" })).await;
    // Someone else's Readings are not Ann's.
    let bobs = item(&u, &u.bob, "audio", "owned").await;
    finished(&u, &u.bob, &bobs, "2026-01-01").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(year["year"], 2026);
    assert_eq!(year["books_finished"], 3);
    assert_eq!(year["abandoned"], 1);
    assert_eq!(monthly(&year), [1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(year["formats"], formats(2, 1, 0));
    // None of these Editions has a page count.
    assert_eq!(year["pages_read"], 0);
    assert_eq!(year["finished_without_page_count"], 3);
    assert_eq!(year["goal"], json!(null));

    let all = stats(&u, &u.ann, OWN).await;
    assert_eq!(all["year"], json!(null));
    assert_eq!(all["months"], json!(null));
    assert_eq!(all["books_finished"], 4);
    assert_eq!(all["abandoned"], 2);
    assert_eq!(all["formats"], formats(2, 2, 0));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_year_with_nothing_is_all_zeros(pool: PgPool) {
    let u = users(pool).await;
    let paper = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &paper, "2025-03-01").await;
    let cozy = create_tag(&u, "Cozy", false, false).await;
    apply(&u, &u.ann, &paper, &cozy).await;

    let empty = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(empty["books_finished"], 0);
    assert_eq!(empty["abandoned"], 0);
    assert_eq!(monthly(&empty), [0; 12]);
    assert_eq!(empty["formats"], formats(0, 0, 0));
    assert_eq!(empty["top_tags"], json!([]));
    assert_eq!(empty["average_rating"], json!(null));
    assert_eq!(empty["active_years"], json!([2025]));
}

async fn apply(u: &Users, bearer: &str, item: &str, tag: &str) {
    let path = format!("/me/library/items/{item}/tags/{tag}");
    let (status, body) = api(&u.app, "PUT", &path, Some(bearer), None).await;
    assert!(status < 300, "{status} {body}");
}

/// `(name, books)` of each top Tag, in order.
fn top(stats: &Value) -> Vec<(&str, i64)> {
    let rows = stats["top_tags"].as_array().unwrap();
    rows.iter()
        .map(|r| {
            let name = r["tag"]["name"].as_str().unwrap();
            (name, r["books"].as_i64().unwrap())
        })
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_top_ten_tags_count_each_finished_book_once(pool: PgPool) {
    let u = users(pool).await;
    let first = item(&u, &u.ann, "physical", "owned").await;
    let second = item(&u, &u.ann, "physical", "owned").await;
    let unfinished = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &first, "2026-01-01").await;
    finished(&u, &u.ann, &first, "2026-02-01").await; // still one book
    finished(&u, &u.ann, &second, "2026-03-01").await;
    abandoned(&u, &u.ann, &unfinished, "2026-04-01").await;

    // Eleven Tags: "Zest" is on two books, ten others on one.
    let zest = create_tag(&u, "Zest", false, false).await;
    let cozy = create_tag(&u, "Cozy", false, true).await;
    for book in [&first, &second] {
        apply(&u, &u.ann, book, &zest).await;
    }
    apply(&u, &u.ann, &first, &cozy).await;
    for name in ["b", "c", "d", "e", "f", "g", "h", "i", "j"] {
        let id = create_tag(&u, name, false, false).await;
        apply(&u, &u.ann, &first, &id).await;
    }
    let dropped = create_tag(&u, "Dropped", false, false).await;
    apply(&u, &u.ann, &unfinished, &dropped).await;

    let all = stats(&u, &u.ann, OWN).await;
    // By count, then name ignoring case; "j" is the one cut.
    let expected = [
        ("Zest", 2),
        ("b", 1),
        ("c", 1),
        ("Cozy", 1),
        ("d", 1),
        ("e", 1),
        ("f", 1),
        ("g", 1),
        ("h", 1),
        ("i", 1),
    ];
    assert_eq!(top(&all), expected);
    let cozy = &all["top_tags"][3]["tag"];
    assert_eq!(cozy["is_mood"], true);
    assert_eq!(cozy["color"], "#aa00ff");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewers_get_spoiler_tags_flagged_as_spoilers(pool: PgPool) {
    let u = users(pool).await;
    let book = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &book, "2026-01-01").await;
    for n in 0..10 {
        let id = create_tag(&u, &format!("a{n}"), true, false).await;
        apply(&u, &u.ann, &book, &id).await;
    }
    let viewed = library_path(&u, &u.ann, "stats").await;

    for viewer in [&u.ann, &u.bob] {
        let seen = stats(&u, viewer, &viewed).await;
        assert_eq!(top(&seen).len(), 10);
        assert_eq!(top(&seen)[0], ("a0", 1));
        assert_eq!(seen["top_tags"][0]["tag"]["is_spoiler"], true);
    }
}

async fn rate(u: &Users, bearer: &str, item: &str, rating: i64) {
    let path = format!("/me/library/items/{item}");
    let body = json!({ "rating": rating });
    let (status, body) = api(&u.app, "PATCH", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{body}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_average_rating_counts_each_finished_book_once(pool: PgPool) {
    let u = users(pool).await;
    // Four books rated 4, 4, 4 and 5 average 4.25: half rounds up.
    let mut books = Vec::new();
    for rating in [4, 4, 4, 5] {
        let book = item(&u, &u.ann, "physical", "owned").await;
        finished(&u, &u.ann, &book, "2026-01-01").await;
        rate(&u, &u.ann, &book, rating).await;
        books.push(book);
    }
    finished(&u, &u.ann, &books[3], "2026-02-01").await; // a re-read
    let unrated = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &unrated, "2026-01-01").await;
    let unread = item(&u, &u.ann, "physical", "owned").await;
    rate(&u, &u.ann, &unread, 1).await;

    assert_eq!(stats(&u, &u.ann, OWN).await["average_rating"], 4.3);
    let empty = stats(&u, &u.ann, "/me/library/stats?year=2020").await;
    assert_eq!(empty["average_rating"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn active_years_hold_a_start_a_finish_or_a_progress_entry(pool: PgPool) {
    let u = users(pool).await;
    let book = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &book, "2030-01-01").await;
    abandoned(&u, &u.ann, &book, "2019-01-01").await;
    let open = create_reading(&u, &u.ann, &book, json!({ "started_on": "2022-05-01" })).await;
    let path = format!("/me/library/items/{book}/readings/{open}/progress");
    let body = json!({ "position": 3, "on": "2024-07-01" });
    let (status, entry) = api(&u.app, "POST", &path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{entry}");

    let asked = stats(&u, &u.ann, "/me/library/stats?year=2030").await;
    assert_eq!(asked["active_years"], json!([2019, 2022, 2024, 2030]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_unknown_library_has_no_stats(pool: PgPool) {
    let u = users(pool).await;
    let book = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &book, "2026-01-01").await;
    let viewed = library_path(&u, &u.ann, "stats").await;

    for path in [OWN, viewed.as_str()] {
        assert_eq!(stats(&u, &u.ann, path).await["books_finished"], 1);
    }
    assert_eq!(stats(&u, &u.bob, &viewed).await["books_finished"], 1);
    let unknown = format!("/libraries/{}/stats", uuid::Uuid::now_v7());
    let (status, problem) = api(&u.app, "GET", &unknown, Some(&u.bob), None).await;
    assert_eq!((status, &problem["code"]), (404, &json!("not_found")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn stats_need_a_login(pool: PgPool) {
    let u = users(pool).await;
    let viewed = library_path(&u, &u.ann, "stats").await;
    for path in [OWN, viewed.as_str()] {
        let (status, _) = api(&u.app, "GET", path, None, None).await;
        assert_eq!(status, 401, "{path}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_year_outside_1_to_9999_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let viewed = library_path(&u, &u.ann, "stats").await;
    for path in [OWN, viewed.as_str()] {
        for year in [0_i64, -1, 10_000, 99_999_999_999] {
            let path = format!("{path}?year={year}");
            let (status, problem) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
            assert_eq!(
                (status, &problem["code"], &problem["detail"]),
                (
                    422,
                    &json!("validation"),
                    &json!("year must be between 1 and 9999")
                )
            );
        }
        for year in [1, 9999] {
            stats(&u, &u.ann, &format!("{path}?year={year}")).await;
        }
    }
}

/// `pages_read` of each of the 12 monthly rows.
fn monthly_pages(stats: &Value) -> Vec<i64> {
    let rows = stats["months"].as_array().expect("monthly rows");
    rows.iter()
        .map(|r| r["pages_read"].as_i64().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn pages_gained_past_the_furthest_point_count_on_the_day_logged(pool: PgPool) {
    let u = users(pool).await;
    let (item, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    let open = create_reading(&u, &u.ann, &item, json!({ "started_on": "2025-11-01" })).await;
    // 50 new pages, then 70, none going back, then 30 past the furthest point.
    log_progress(&u, &u.ann, &item, &open, 50, "2025-11-10").await;
    log_progress(&u, &u.ann, &item, &open, 120, "2025-12-10").await;
    log_progress(&u, &u.ann, &item, &open, 80, "2026-01-10").await;
    log_progress(&u, &u.ann, &item, &open, 150, "2026-02-10").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(year["pages_read"], 30);
    assert_eq!(monthly_pages(&year), [0, 30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let before = stats(&u, &u.ann, "/me/library/stats?year=2025").await;
    assert_eq!(before["pages_read"], 120);
    assert_eq!(monthly_pages(&before)[10..], [50, 70]);

    // Finishing adds the other 150 pages, in the month of the finish.
    let done = json!({ "finished_on": "2026-03-05", "outcome": "finished" });
    change_reading(&u, &u.ann, &item, &open, done).await;
    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(year["pages_read"], 180);
    assert_eq!(
        monthly_pages(&year),
        [0, 30, 150, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(stats(&u, &u.ann, OWN).await["pages_read"], 300);
}

/// An entry of an ebook or audiobook converts through its unit's own Length.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn chapters_and_remaining_minutes_convert_into_pages(pool: PgPool) {
    let u = users(pool).await;
    let (ebook, _) = book(&u, &u.ann, "ebook", [Some(300), Some(10), None]).await;
    let (audio, _) = book(&u, &u.ann, "audio", [Some(200), None, Some(600)]).await;
    let chapters = create_reading(&u, &u.ann, &ebook, json!({})).await;
    // Three chapters of ten are behind: 90 pages.
    log_progress(&u, &u.ann, &ebook, &chapters, 4, "2026-01-10").await;
    let minutes = create_reading(&u, &u.ann, &audio, json!({})).await;
    // 450 of 600 minutes left: a quarter of 200 pages.
    log_progress(&u, &u.ann, &audio, &minutes, 450, "2026-02-10").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(monthly_pages(&year)[..3], [90, 50, 0]);
    assert_eq!(year["pages_read"], 140);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_reading_counts_from_zero_and_only_a_finish_completes_it(pool: PgPool) {
    let u = users(pool).await;
    let (item, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    // Finished with no entries: the whole book.
    finished(&u, &u.ann, &item, "2026-01-01").await;
    // A re-read, logged then finished.
    let again = create_reading(&u, &u.ann, &item, json!({})).await;
    log_progress(&u, &u.ann, &item, &again, 100, "2026-02-01").await;
    let done = json!({ "finished_on": "2026-03-01", "outcome": "finished" });
    change_reading(&u, &u.ann, &item, &again, done).await;
    // Abandoned: only what was logged.
    let dropped = create_reading(&u, &u.ann, &item, json!({})).await;
    log_progress(&u, &u.ann, &item, &dropped, 40, "2026-04-01").await;
    let stopped = json!({ "finished_on": "2026-05-01", "outcome": "abandoned" });
    change_reading(&u, &u.ann, &item, &dropped, stopped).await;
    // Someone else's pages are not Ann's.
    let (bobs, _) = book(&u, &u.bob, "physical", PAPER_300).await;
    finished(&u, &u.bob, &bobs, "2026-01-01").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(monthly_pages(&year)[..5], [300, 100, 200, 40, 0]);
    assert_eq!(year["pages_read"], 640);
    assert_eq!(year["finished_without_page_count"], 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_page_count_filled_later_changes_past_pages(pool: PgPool) {
    let u = users(pool).await;
    let (item, edition) = book(&u, &u.ann, "physical", [None, None, None]).await;
    let open = create_reading(&u, &u.ann, &item, json!({})).await;
    log_progress(&u, &u.ann, &item, &open, 120, "2026-01-10").await;
    let done = json!({ "finished_on": "2026-02-10", "outcome": "finished" });
    change_reading(&u, &u.ann, &item, &open, done).await;

    let before = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(before["pages_read"], 0);
    assert_eq!(before["finished_without_page_count"], 1);
    // The period's finishes only.
    let other = stats(&u, &u.ann, "/me/library/stats?year=2025").await;
    assert_eq!(other["finished_without_page_count"], 0);

    let path = format!("/editions/{edition}/length");
    let body = json!({ "page_count": 300 });
    let (status, body) = api(&u.app, "POST", &path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200, "{body}");

    let after = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(monthly_pages(&after)[..2], [120, 180]);
    assert_eq!(after["finished_without_page_count"], 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn old_entries_convert_in_their_own_unit_after_a_format_correction(pool: PgPool) {
    let edition = shared_edition(&pool, "9780140328721", "Matilda").await;
    sqlx::query("UPDATE editions SET page_count = 300, chapter_count = 30 WHERE id = $1")
        .bind(edition)
        .execute(&pool)
        .await
        .unwrap();
    let u = users(pool).await;
    let body = json!({ "edition_id": edition.to_string(), "ownership": "owned" });
    let path = "/me/library/items";
    let (status, item) = api(&u.app, "POST", path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{item}");
    let item = item["id"].as_str().unwrap();
    let open = create_reading(&u, &u.ann, item, json!({})).await;
    log_progress(&u, &u.ann, item, &open, 60, "2026-01-10").await;

    let path = format!("/editions/{edition}");
    let body = json!({ "format": "ebook" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{body}");
    // The 11th chapter of 30: 100 pages, 40 past the page entry.
    log_progress(&u, &u.ann, item, &open, 11, "2026-02-10").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(monthly_pages(&year)[..2], [60, 40]);
}

fn goal(unit: &str, target: i64, progress: i64, reached_on: Option<&str>) -> Value {
    json!({ "unit": unit, "target": target, "progress": progress, "reached_on": reached_on })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_books_goal_is_reached_on_the_finish_that_meets_the_target(pool: PgPool) {
    let u = users(pool).await;
    let (item, _) = book(&u, &u.ann, "physical", [None, None, None]).await;
    let year = "/me/library/stats?year=2026";
    assert_eq!(stats(&u, &u.ann, year).await["goal"], json!(null));

    finished(&u, &u.ann, &item, "2025-12-31").await; // last year's
    finished(&u, &u.ann, &item, "2026-03-01").await;
    finished(&u, &u.ann, &item, "2026-01-01").await;
    abandoned(&u, &u.ann, &item, "2026-02-01").await; // never counts
    finished(&u, &u.ann, &item, "2026-04-01").await;

    set_goal(&u, &u.ann, 2026, "books", 2).await;
    let met = goal("books", 2, 3, Some("2026-03-01"));
    assert_eq!(stats(&u, &u.ann, year).await["goal"], met);
    set_goal(&u, &u.ann, 2026, "books", 4).await;
    let short = goal("books", 4, 3, None);
    assert_eq!(stats(&u, &u.ann, year).await["goal"], short);
    // All time has no goal.
    assert_eq!(stats(&u, &u.ann, OWN).await["goal"], json!(null));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_pages_goal_is_reached_the_first_day_the_total_gets_there(pool: PgPool) {
    let u = users(pool).await;
    let (first, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    let (second, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    let one = create_reading(&u, &u.ann, &first, json!({})).await;
    let two = create_reading(&u, &u.ann, &second, json!({})).await;
    // The two Readings take turns: 100, then 150, 250, 300 in all.
    log_progress(&u, &u.ann, &first, &one, 100, "2026-01-01").await;
    log_progress(&u, &u.ann, &second, &two, 50, "2026-02-01").await;
    log_progress(&u, &u.ann, &first, &one, 200, "2026-03-01").await;
    log_progress(&u, &u.ann, &second, &two, 100, "2026-04-01").await;

    let year = "/me/library/stats?year=2026";
    set_goal(&u, &u.ann, 2026, "pages", 250).await;
    let met = goal("pages", 250, 300, Some("2026-03-01"));
    assert_eq!(stats(&u, &u.ann, year).await["goal"], met);
    set_goal(&u, &u.ann, 2026, "pages", 301).await;
    let short = goal("pages", 301, 300, None);
    assert_eq!(stats(&u, &u.ann, year).await["goal"], short);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_goal_shows_to_every_viewer(pool: PgPool) {
    let u = users(pool).await;
    let (item, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    finished(&u, &u.ann, &item, "2026-01-01").await;
    set_goal(&u, &u.ann, 2026, "pages", 300).await;
    let viewed = format!("{}?year=2026", library_path(&u, &u.ann, "stats").await);

    let seen = stats(&u, &u.bob, &viewed).await;
    assert_eq!(seen["goal"], goal("pages", 300, 300, Some("2026-01-01")));
    assert_eq!(seen["pages_read"], 300);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reading_ended_without_a_date_counts_over_all_time_only(pool: PgPool) {
    let u = cast(pool).await;
    let (first, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    let (second, _) = book(&u, &u.ann, "physical", PAPER_300).await;
    // 100 pages logged on a known day, then finished on an unknown one.
    let open = create_reading(&u, &u.ann, &first, json!({})).await;
    let entries = format!("/me/library/items/{first}/readings/{open}/progress");
    let body = Some(json!({ "position": 100, "on": "2026-03-01" }));
    let (status, body) = api(&u.app, "POST", &entries, Some(&u.ann), body).await;
    assert_eq!(status, 201, "{body}");
    change_reading(&u, &u.ann, &first, &open, json!({ "outcome": "finished" })).await;
    finished(&u, &u.ann, &second, "2025-05-05").await;
    create_reading(&u, &u.ann, &second, json!({ "outcome": "abandoned" })).await;
    set_goal(&u, &u.ann, 2026, "pages", 150).await;

    let all = stats(&u, &u.ann, OWN).await;
    assert_eq!(all["books_finished"], 2);
    assert_eq!(all["abandoned"], 1);
    assert_eq!(all["formats"], formats(2, 0, 0));
    // 300 dated, 100 logged, and the 200 left of the undated finish.
    assert_eq!(all["pages_read"], 600);
    assert_eq!(all["active_years"], json!([2025, 2026]));

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(year["books_finished"], 0);
    assert_eq!(year["abandoned"], 0);
    assert_eq!(year["pages_read"], 100);
    assert_eq!(year["goal"]["progress"], 100);

    let earned = badges(&u, &u.ann).await;
    assert_eq!(
        earned,
        json!([{ "key": "books_finished_1", "earned_on": "2025-05-05", "year": null }])
    );
}

/// Chapters read, minutes listened, and the finished ebooks and audiobooks
/// whose own Length is unknown.
fn own_units(stats: &Value) -> [i64; 4] {
    [
        "chapters_read",
        "minutes_listened",
        "finished_without_chapter_count",
        "finished_without_duration",
    ]
    .map(|key| {
        stats[key]
            .as_i64()
            .unwrap_or_else(|| panic!("{key} in {stats}"))
    })
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn chapters_and_listening_count_in_their_own_units(pool: PgPool) {
    let u = users(pool).await;
    let (ebook, _) = book(&u, &u.ann, "ebook", [None, Some(10), None]).await;
    let (audio, _) = book(&u, &u.ann, "audio", [None, None, Some(600)]).await;
    let chapters = create_reading(&u, &u.ann, &ebook, json!({})).await;
    // Three chapters are behind; going back gains nothing.
    log_progress(&u, &u.ann, &ebook, &chapters, 4, "2025-12-10").await;
    log_progress(&u, &u.ann, &ebook, &chapters, 2, "2026-01-05").await;
    // The finish credits the other seven.
    let done = json!({ "finished_on": "2026-01-10", "outcome": "finished" });
    change_reading(&u, &u.ann, &ebook, &chapters, done).await;
    let minutes = create_reading(&u, &u.ann, &audio, json!({})).await;
    log_progress(&u, &u.ann, &audio, &minutes, 450, "2026-02-10").await;
    let stopped = json!({ "finished_on": "2026-03-01", "outcome": "abandoned" });
    change_reading(&u, &u.ann, &audio, &minutes, stopped).await;
    // Finished with no entries: the whole duration.
    finished(&u, &u.ann, &audio, "2026-04-01").await;
    // A paper book has no chapters read, whatever its Length holds.
    let (paper, _) = book(&u, &u.ann, "physical", [Some(100), Some(20), Some(90)]).await;
    finished(&u, &u.ann, &paper, "2026-05-01").await;

    let before = stats(&u, &u.ann, "/me/library/stats?year=2025").await;
    assert_eq!(own_units(&before), [3, 0, 0, 0]);
    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(own_units(&year), [7, 750, 0, 0]);
    let all = stats(&u, &u.ann, OWN).await;
    assert_eq!(own_units(&all), [10, 750, 0, 0]);
    // Only the paper book has a page count: these figures add no pages.
    assert_eq!(all["pages_read"], 100);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn without_a_length_only_what_the_entries_prove_counts(pool: PgPool) {
    let u = users(pool).await;
    let (ebook, _) = book(&u, &u.ann, "ebook", [None, None, None]).await;
    let (audio, _) = book(&u, &u.ann, "audio", [None, None, None]).await;
    let chapters = create_reading(&u, &u.ann, &ebook, json!({})).await;
    log_progress(&u, &u.ann, &ebook, &chapters, 4, "2026-01-10").await;
    let done = json!({ "finished_on": "2026-01-20", "outcome": "finished" });
    change_reading(&u, &u.ann, &ebook, &chapters, done).await;
    // The first entry proves no listening; the next one, two hours and a half.
    let minutes = create_reading(&u, &u.ann, &audio, json!({})).await;
    log_progress(&u, &u.ann, &audio, &minutes, 450, "2026-02-10").await;
    log_progress(&u, &u.ann, &audio, &minutes, 300, "2026-03-10").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(own_units(&year), [3, 150, 1, 0]);

    // Finished on an unknown date: the 300 minutes left, over all time only.
    change_reading(
        &u,
        &u.ann,
        &audio,
        &minutes,
        json!({ "outcome": "finished" }),
    )
    .await;
    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(own_units(&year), [3, 150, 1, 0]);
    let all = stats(&u, &u.ann, OWN).await;
    assert_eq!(own_units(&all), [3, 450, 1, 1]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_entry_keeps_its_unit_after_a_format_correction(pool: PgPool) {
    let edition = shared_edition(&pool, "9780140328721", "Matilda").await;
    sqlx::query("UPDATE editions SET format = 'ebook', chapter_count = 30 WHERE id = $1")
        .bind(edition)
        .execute(&pool)
        .await
        .unwrap();
    let u = users(pool).await;
    let body = json!({ "edition_id": edition.to_string(), "ownership": "owned" });
    let path = "/me/library/items";
    let (status, item) = api(&u.app, "POST", path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{item}");
    let item = item["id"].as_str().unwrap();
    let open = create_reading(&u, &u.ann, item, json!({})).await;
    log_progress(&u, &u.ann, item, &open, 11, "2026-01-10").await;

    let path = format!("/editions/{edition}");
    let body = json!({ "format": "physical" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{body}");
    // Now a paper book: its finish adds no chapters.
    let done = json!({ "finished_on": "2026-02-10", "outcome": "finished" });
    change_reading(&u, &u.ann, item, &open, done).await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(own_units(&year), [10, 0, 0, 0]);
}

/// As for Badges, a goal is not met by a day that has not come.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_finish_dated_after_today_does_not_count_toward_the_goal_yet(pool: PgPool) {
    let u = cast(pool).await;
    let book = item(&u, &u.ann, "physical", "owned").await;
    set_goal(&u, &u.ann, 2026, "books", 1).await;
    finished(&u, &u.ann, &book, "2026-12-01").await;

    let year = stats(&u, &u.ann, "/me/library/stats?year=2026").await;
    assert_eq!(year["goal"], goal("books", 1, 0, None));
}
