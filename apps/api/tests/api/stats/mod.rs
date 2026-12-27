//! Stats, Reading goals, Streak and Badges.

mod badges;
mod finished;
mod goals;
mod library;
mod loans_given;

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

const OWN_BADGES: &str = "/me/library/badges";

const PAPER_300: [Option<i32>; 3] = [Some(300), None, None];

/// The cast, on a day when "today" in Paris is 2026-03-10.
async fn cast(pool: PgPool) -> Users {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    u
}

/// A new manual Edition with this body, added to the Library of `bearer`;
/// returns the Library Item's id and the Edition's.
async fn add_new(u: &Users, bearer: &str, edition: Value, ownership: &str) -> (String, String) {
    let edition = create_manual_edition(u, bearer, edition).await;
    let edition = edition["id"].as_str().unwrap().to_string();
    let item = add_to_library(u, bearer, &edition, ownership).await;
    (item, edition)
}

/// A book of this Format and Length (pages, chapters, minutes), owned by
/// `bearer`; returns the Library Item's id and the Edition's.
async fn book(u: &Users, bearer: &str, format: &str, length: [Option<i32>; 3]) -> (String, String) {
    let body = json!({
        "title": "Book", "format": format, "page_count": length[0],
        "chapter_count": length[1], "duration_minutes": length[2],
    });
    add_new(u, bearer, body, "owned").await
}

/// A book without any Length; returns the Library Item's id.
async fn item(u: &Users, bearer: &str, format: &str, ownership: &str) -> String {
    let body = json!({ "title": "Book", "format": format });
    add_new(u, bearer, body, ownership).await.0
}

/// A new Reading, finished on `on`.
async fn finished(u: &Users, bearer: &str, item: &str, on: &str) -> String {
    create_reading(u, bearer, item, json!({ "finished_on": on })).await
}

async fn set_goal(u: &Users, bearer: &str, year: i32, unit: &str, target: i32) {
    let path = format!("/me/reading-goals/{year}");
    let body = json!({ "unit": unit, "target": target });
    let (status, goal) = api(&u.app, "PUT", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{goal}");
}

/// The path of `what` under the Library of `bearer`, as others ask for it.
async fn library_path(u: &Users, bearer: &str, what: &str) -> String {
    format!("/libraries/{}/{what}", library_id(u, bearer).await)
}

async fn badges(u: &Users, bearer: &str) -> Value {
    let (status, body) = api(&u.app, "GET", OWN_BADGES, Some(bearer), None).await;
    assert_eq!(status, 200, "{body}");
    body["badges"].clone()
}
