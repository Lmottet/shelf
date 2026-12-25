//! Stats, Reading goals, Streak and Badges.

mod badges;
mod goals;
mod library;
mod loans_given;

use crate::support::*;
use serde_json::{Value, json};

const PAPER_300: [Option<i32>; 3] = [Some(300), None, None];

/// A new manual Edition with this body, added to the Library of `bearer`;
/// returns the Library Item's id and the Edition's.
async fn add_new(u: &Users, bearer: &str, edition: Value, ownership: &str) -> (String, String) {
    let (status, edition) = api(&u.app, "POST", "/editions", Some(bearer), Some(edition)).await;
    assert_eq!(status, 201, "{edition}");
    let body = json!({ "edition_id": edition["id"], "ownership": ownership });
    let path = "/me/library/items";
    let (status, item) = api(&u.app, "POST", path, Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{item}");
    let text = |v: &Value| v.as_str().unwrap().to_string();
    (text(&item["id"]), text(&edition["id"]))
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

async fn reading(u: &Users, bearer: &str, item: &str, body: Value) -> String {
    let path = format!("/me/library/items/{item}/readings");
    let (status, reading) = api(&u.app, "POST", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{reading}");
    reading["id"].as_str().unwrap().to_string()
}

/// A new Reading, finished on `on`.
async fn finished(u: &Users, bearer: &str, item: &str, on: &str) -> String {
    reading(u, bearer, item, json!({ "finished_on": on })).await
}

async fn log(u: &Users, bearer: &str, item: &str, reading: &str, position: i32, on: &str) {
    let path = format!("/me/library/items/{item}/readings/{reading}/progress");
    let body = json!({ "position": position, "on": on });
    let (status, entry) = api(&u.app, "POST", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 201, "{entry}");
}

async fn set_goal(u: &Users, bearer: &str, year: i32, unit: &str, target: i32) {
    let path = format!("/me/reading-goals/{year}");
    let body = json!({ "unit": unit, "target": target });
    let (status, goal) = api(&u.app, "PUT", &path, Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{goal}");
}

/// The path of `what` under the Library of `bearer`, as others ask for it.
async fn library_path(u: &Users, bearer: &str, what: &str) -> String {
    let (status, library) = api(&u.app, "GET", "/me/library", Some(bearer), None).await;
    assert_eq!(status, 200, "{library}");
    format!("/libraries/{}/{what}", library["id"].as_str().unwrap())
}

async fn set_visible(u: &Users, bearer: &str) {
    let body = json!({ "visibility": "visible" });
    let (status, library) = api(&u.app, "PATCH", "/me/library", Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{library}");
}
