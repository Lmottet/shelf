//! What the group is reading now: the other Users' open Readings, by person.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn reading_now(u: &Users, bearer: &str) -> Value {
    let (status, body) = api(&u.app, "GET", "/libraries/reading", Some(bearer), None).await;
    assert_eq!(status, 200, "{body}");
    body
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_person_is_listed_with_their_library_and_the_books_they_are_reading(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let body = json!({ "title": "Dune", "format": "physical", "page_count": 200 });
    let edition = create_manual_edition(&u, &u.ann, body).await;
    let edition_id = edition["id"].as_str().unwrap();
    let item = add_to_library(&u, &u.ann, edition_id, "owned").await;
    let reading = create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-05" })).await;
    log_progress(&u, &u.ann, &item, &reading, 50, "2026-01-06").await;

    assert_eq!(
        reading_now(&u, &u.bob).await,
        json!([{
            "user": { "id": ann, "display_name": "Ann" },
            "library_id": library_id(&u, &u.ann).await,
            "books": [{
                "edition": edition,
                "item_id": item,
                "progress": { "unit": "page", "position": 50, "percent": 25 },
            }],
        }])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_now_requires_login(pool: PgPool) {
    let u = users(pool).await;
    let (status, _) = api(&u.app, "GET", "/libraries/reading", None, None).await;
    assert_eq!(status, 401);
}

/// Add a new physical book of `pages` pages to `bearer`'s Library and start
/// reading it; returns the item and the Reading.
async fn start(
    u: &Users,
    bearer: &str,
    title: &str,
    pages: Option<i32>,
    started_on: Option<&str>,
) -> (String, String) {
    let body = json!({ "title": title, "format": "physical", "page_count": pages });
    let edition = create_manual_edition(u, bearer, body).await;
    let edition = edition["id"].as_str().unwrap();
    let item = add_to_library(u, bearer, edition, "owned").await;
    let body = json!({ "started_on": started_on });
    let reading = create_reading(u, bearer, &item, body).await;
    (item, reading)
}

/// The names listed, in order.
fn names(answer: &Value) -> Vec<&str> {
    let people = answer.as_array().unwrap().iter();
    people
        .map(|p| p["user"]["display_name"].as_str().unwrap())
        .collect()
}

/// The titles of the person at `index`, in order.
fn titles(answer: &Value, index: usize) -> Vec<&str> {
    let books = answer[index]["books"].as_array().unwrap().iter();
    books
        .map(|b| b["edition"]["title"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_others_with_a_name_and_an_open_reading_are_listed(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(reading_now(&u, &u.bob).await, json!([]));

    // Bob is the caller, the Admin has no display name, and Ann has only ended
    // Readings and a book never started.
    set_display_name(&u, &u.bob, "Bob").await;
    start(&u, &u.bob, "Mine", None, None).await;
    start(&u, &u.admin, "Nameless", None, None).await;
    set_display_name(&u, &u.ann, "Ann").await;
    for outcome in ["finished", "abandoned"] {
        let (item, reading) = start(&u, &u.ann, outcome, None, Some("2026-01-05")).await;
        let change = json!({ "finished_on": "2026-01-09", "outcome": outcome });
        change_reading(&u, &u.ann, &item, &reading, change).await;
    }
    add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;

    assert_eq!(reading_now(&u, &u.bob).await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_is_listed_whatever_its_ownership_and_for_each_person_reading_it(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    let edition = shared_edition(&u.pool, "9780140328721", "Shared").await;
    for (bearer, ownership) in [(&u.ann, "borrowed"), (&u.bob, "wishlist")] {
        let item = add_to_library(&u, bearer, edition, ownership).await;
        create_reading(&u, bearer, &item, json!({})).await;
    }

    let answer = reading_now(&u, &u.admin).await;
    assert_eq!(names(&answer), ["Ann", "Bob"]);
    assert_eq!(titles(&answer, 0), ["Shared"]);
    assert_eq!(titles(&answer, 1), ["Shared"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn progress_is_the_logged_position_with_a_percentage_when_the_length_is_known(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let day = Some("2026-01-05");
    let (item, reading) = start(&u, &u.ann, "Known", Some(300), day).await;
    log_progress(&u, &u.ann, &item, &reading, 10, "2026-01-06").await;
    log_progress(&u, &u.ann, &item, &reading, 100, "2026-01-08").await;
    let (item, reading) = start(&u, &u.ann, "Unknown", None, day).await;
    log_progress(&u, &u.ann, &item, &reading, 42, "2026-01-07").await;
    start(&u, &u.ann, "Untouched", Some(300), day).await;

    let answer = reading_now(&u, &u.bob).await;
    let progress: Vec<&Value> = answer[0]["books"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["progress"])
        .collect();
    assert_eq!(titles(&answer, 0), ["Known", "Unknown", "Untouched"]);
    assert_eq!(
        progress,
        [
            &json!({ "unit": "page", "position": 100, "percent": 33 }),
            &json!({ "unit": "page", "position": 42, "percent": null }),
            &Value::Null,
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn people_and_their_books_come_most_recently_active_first(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "bob").await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    set_display_name(&u, &cat, "Cat").await;
    let dee = bearer_for(&u.app, "sub-dee", "dee@example.com", "member").await;
    set_display_name(&u, &dee, "Dee").await;

    // Ann: an old start with a newer entry beats a later start; the book with
    // no date is last. What she finished since counts for nothing.
    start(&u, &u.ann, "Undated", None, None).await;
    let (item, reading) = start(&u, &u.ann, "Logged", None, Some("2026-01-02")).await;
    log_progress(&u, &u.ann, &item, &reading, 5, "2026-01-20").await;
    start(&u, &u.ann, "Started", None, Some("2026-01-10")).await;
    let (item, reading) = start(&u, &u.ann, "Done", None, Some("2026-01-25")).await;
    let change = json!({ "finished_on": "2026-01-28" });
    change_reading(&u, &u.ann, &item, &reading, change).await;
    // bob and Cat tie; Dee has no date at all.
    start(&u, &dee, "Dee's", None, None).await;
    start(&u, &cat, "Cat's", None, Some("2026-01-15")).await;
    start(&u, &u.bob, "Bob's", None, Some("2026-01-15")).await;

    let answer = reading_now(&u, &u.admin).await;
    assert_eq!(names(&answer), ["Ann", "bob", "Cat", "Dee"]);
    assert_eq!(titles(&answer, 0), ["Logged", "Started", "Undated"]);

    // Cat logging moves them ahead of everyone.
    let books = &reading_now(&u, &u.admin).await[2]["books"];
    let item = books[0]["item_id"].as_str().unwrap().to_string();
    let path = format!("/me/library/items/{item}/readings");
    let (_, readings) = api(&u.app, "GET", &path, Some(&cat), None).await;
    let reading = readings[0]["id"].as_str().unwrap();
    log_progress(&u, &cat, &item, reading, 1, "2026-01-22").await;
    assert_eq!(
        names(&reading_now(&u, &u.admin).await),
        ["Cat", "Ann", "bob", "Dee"]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_read_twice_at_once_is_listed_once_and_counts_both_readings(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    let (item, dated) = start(&u, &u.ann, "Twice", Some(100), Some("2026-01-02")).await;
    log_progress(&u, &u.ann, &item, &dated, 30, "2026-01-20").await;
    // An undated open Reading is the current one.
    create_reading(&u, &u.ann, &item, json!({})).await;
    start(&u, &u.bob, "Once", None, Some("2026-01-10")).await;

    let answer = reading_now(&u, &u.admin).await;
    assert_eq!(names(&answer), ["Ann", "Bob"]);
    assert_eq!(titles(&answer, 0), ["Twice"]);
    assert_eq!(answer[0]["books"][0]["progress"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_ended_reading_of_a_book_being_read_again_does_not_count(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    let (item, _) = start(&u, &u.ann, "Again", None, Some("2026-01-02")).await;
    for outcome in ["finished", "abandoned"] {
        let body =
            json!({ "started_on": "2026-01-25", "finished_on": "2026-01-28", "outcome": outcome });
        create_reading(&u, &u.ann, &item, body).await;
    }
    start(&u, &u.bob, "Since", None, Some("2026-01-10")).await;

    assert_eq!(names(&reading_now(&u, &u.admin).await), ["Bob", "Ann"]);
}
