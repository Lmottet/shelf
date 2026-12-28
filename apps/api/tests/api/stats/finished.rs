//! The finished Readings of a Library, listed.

use super::*;
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const OWN: &str = "/me/library/finished-readings";

async fn finished_readings(u: &Users, bearer: &str, path: &str) -> Vec<Value> {
    let (status, body) = api(&u.app, "GET", path, Some(bearer), None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().expect("a list").clone()
}

/// The Reading ids of the list, in order.
fn ids(readings: &[Value]) -> Vec<&str> {
    readings
        .iter()
        .map(|r| r["reading_id"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_list_holds_what_books_finished_counts_newest_first(pool: PgPool) {
    let u = users(pool).await;
    let (paper, edition) = book(&u, &u.ann, "physical", PAPER_300).await;
    let wanted = item(&u, &u.ann, "ebook", "wishlist").await;
    let first = finished(&u, &u.ann, &paper, "2026-01-03").await;
    let reread = finished(&u, &u.ann, &paper, "2026-03-31").await;
    let wish = finished(&u, &u.ann, &wanted, "2026-03-01").await;
    let old = finished(&u, &u.ann, &wanted, "2025-12-31").await;
    let stopped = json!({ "finished_on": "2026-05-05", "outcome": "abandoned" });
    create_reading(&u, &u.ann, &paper, stopped).await;
    create_reading(&u, &u.ann, &paper, json!({ "started_on": "2026-06-01" })).await;
    let bobs = item(&u, &u.bob, "audio", "owned").await;
    finished(&u, &u.bob, &bobs, "2026-01-01").await;

    let year = finished_readings(&u, &u.ann, &format!("{OWN}?year=2026")).await;
    assert_eq!(ids(&year), [&reread, &wish, &first]);
    assert_eq!(year[0]["library_item_id"], json!(paper));
    assert_eq!(year[0]["edition"]["id"], json!(edition));
    assert_eq!(year[0]["edition"]["title"], "Book");
    assert_eq!(year[0]["finished_on"], "2026-03-31");
    assert_eq!(year[2]["edition"]["id"], json!(edition));

    let all = finished_readings(&u, &u.ann, OWN).await;
    assert_eq!(ids(&all), [&reread, &wish, &first, &old]);

    for (query, list) in [("?year=2026", &year), ("", &all)] {
        let path = format!("/me/library/stats{query}");
        let (_, stats) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(stats["books_finished"], list.len(), "{path}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn readings_finished_the_same_day_list_the_last_recorded_first(pool: PgPool) {
    let u = cast(pool).await;
    let one = item(&u, &u.ann, "physical", "owned").await;
    let two = item(&u, &u.ann, "physical", "owned").await;
    let first = finished(&u, &u.ann, &two, "2026-03-01").await;
    u.app.clock.set(datetime!(2026-03-10 12:01 UTC));
    let second = finished(&u, &u.ann, &one, "2026-03-01").await;

    let all = finished_readings(&u, &u.ann, OWN).await;
    assert_eq!(ids(&all), [&second, &first]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_entry_has_the_items_rating_and_no_notes(pool: PgPool) {
    let u = users(pool).await;
    let rated = item(&u, &u.ann, "physical", "owned").await;
    let unrated = item(&u, &u.ann, "physical", "owned").await;
    let path = format!("/me/library/items/{rated}");
    let change = json!({ "rating": 4, "notes": "loved the ending" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.ann), Some(change)).await;
    assert_eq!(status, 200, "{body}");
    finished(&u, &u.ann, &unrated, "2026-01-01").await;
    finished(&u, &u.ann, &rated, "2026-02-01").await;

    let all = finished_readings(&u, &u.ann, OWN).await;
    assert_eq!(all[0]["rating"], 4);
    assert_eq!(all[1]["rating"], json!(null));
    assert!(!json!(all).to_string().contains("loved the ending"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_member_reads_the_same_list(pool: PgPool) {
    let u = users(pool).await;
    let book = item(&u, &u.ann, "physical", "owned").await;
    finished(&u, &u.ann, &book, "2025-01-01").await;
    finished(&u, &u.ann, &book, "2026-01-01").await;
    let viewed = library_path(&u, &u.ann, "finished-readings").await;

    for (query, listed) in [("", 2), ("?year=2025", 1)] {
        let own = finished_readings(&u, &u.ann, &format!("{OWN}{query}")).await;
        let seen = finished_readings(&u, &u.bob, &format!("{viewed}{query}")).await;
        assert_eq!(seen, own, "{query}");
        assert_eq!(own.len(), listed, "{query}");
    }
    let unknown = format!("/libraries/{}/finished-readings", uuid::Uuid::now_v7());
    let (status, problem) = api(&u.app, "GET", &unknown, Some(&u.bob), None).await;
    assert_eq!((status, &problem["code"]), (404, &json!("not_found")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_list_needs_a_login_and_a_real_year(pool: PgPool) {
    let u = users(pool).await;
    let viewed = library_path(&u, &u.ann, "finished-readings").await;
    for path in [OWN, viewed.as_str()] {
        let (status, _) = api(&u.app, "GET", path, None, None).await;
        assert_eq!(status, 401, "{path}");
        for year in [0_i64, 10_000] {
            let path = format!("{path}?year={year}");
            let (status, _) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
            assert_eq!(status, 422, "{path}");
        }
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn books_finished_on_an_unknown_date_come_last_over_all_time(pool: PgPool) {
    let u = users(pool).await;
    let paper = item(&u, &u.ann, "physical", "owned").await;
    let body = json!({ "outcome": "finished" });
    let first = create_reading(&u, &u.ann, &paper, body.clone()).await;
    let dated = finished(&u, &u.ann, &paper, "1999-01-01").await;
    u.app.clock.advance(time::Duration::minutes(1));
    let second = create_reading(&u, &u.ann, &paper, body).await;

    let all = finished_readings(&u, &u.ann, OWN).await;
    assert_eq!(ids(&all), [&dated, &second, &first]);
    assert_eq!(all[1]["finished_on"], json!(null));

    let year = finished_readings(&u, &u.ann, &format!("{OWN}?year=1999")).await;
    assert_eq!(ids(&year), [&dated]);

    let url = format!("/me/library/items/{paper}");
    let rating = Some(json!({ "rating": 4 }));
    let (status, body) = api(&u.app, "PATCH", &url, Some(&u.ann), rating).await;
    assert_eq!(status, 200, "{body}");
    for (query, books, january) in [("", 3, None), ("?year=1999", 1, Some(1))] {
        let path = format!("/me/library/stats{query}");
        let (_, stats) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(stats["books_finished"], books, "{path}");
        assert_eq!(stats["finished_without_page_count"], books, "{path}");
        assert_eq!(stats["average_rating"], 4.0, "{path}");
        assert_eq!(
            stats["months"][0]["books_finished"],
            json!(january),
            "{path}"
        );
    }
}
