//! Steps that several modules take. Those that call the API assert that it
//! worked, showing the answer when it did not, so a test fails where its setup
//! broke. A module whose tests expect a refusal calls the endpoint itself.

use std::fmt::Display;

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{Users, api, shared_edition};

/// Send `body` and answer what comes back, which must have this status.
async fn expect(
    status: u16,
    u: &Users,
    method: &str,
    path: &str,
    bearer: &str,
    body: Option<Value>,
) -> Value {
    let (got, answer) = api(&u.app, method, path, Some(bearer), body).await;
    assert_eq!(got, status, "{method} {path}: {answer}");
    answer
}

fn id_in(answer: &Value) -> String {
    answer["id"].as_str().unwrap().to_string()
}

// ---- Users and their Libraries -----------------------------------------------

/// The id of the User behind `bearer`.
pub(crate) async fn user_id(u: &Users, bearer: &str) -> String {
    id_in(&expect(200, u, "GET", "/me", bearer, None).await)
}

/// Give the User behind `bearer` a display name; returns their id.
pub(crate) async fn set_display_name(u: &Users, bearer: &str, name: &str) -> String {
    let body = json!({ "display_name": name });
    id_in(&expect(200, u, "PATCH", "/me", bearer, Some(body)).await)
}

/// The id of `bearer`'s own Library.
pub(crate) async fn library_id(u: &Users, bearer: &str) -> String {
    id_in(&expect(200, u, "GET", "/me/library", bearer, None).await)
}

/// Make `bearer`'s own Library `visible` or `private`.
pub(crate) async fn set_library_visibility(u: &Users, bearer: &str, visibility: &str) {
    let body = json!({ "visibility": visibility });
    expect(200, u, "PATCH", "/me/library", bearer, Some(body)).await;
}

// ---- Editions and Series -----------------------------------------------------

/// A new manual Edition of `bearer`'s, with this body.
pub(crate) async fn create_manual_edition(u: &Users, bearer: &str, body: Value) -> Value {
    expect(201, u, "POST", "/editions", bearer, Some(body)).await
}

/// Correct a shared Edition as the Admin; returns the Edition.
pub(crate) async fn correct_edition(u: &Users, edition: impl Display, change: Value) -> Value {
    let path = format!("/editions/{edition}");
    expect(200, u, "PATCH", &path, &u.admin, Some(change)).await
}

/// Look an ISBN up; returns the Edition, which must be found.
pub(crate) async fn scan(u: &Users, bearer: &str, isbn: &str) -> Value {
    let body = json!({ "isbn": isbn });
    let answer = expect(200, u, "POST", "/editions/lookup", bearer, Some(body)).await;
    assert_eq!(answer["status"], "found", "{answer}");
    answer["edition"].clone()
}

/// A new Series; returns its id.
pub(crate) async fn create_series(u: &Users, bearer: &str, name: &str) -> String {
    let body = json!({ "name": name });
    id_in(&expect(201, u, "POST", "/series", bearer, Some(body)).await)
}

/// Put the Edition at `place` in the Series; returns the Edition.
pub(crate) async fn put_in_series(
    u: &Users,
    bearer: &str,
    edition: impl Display,
    series: &str,
    place: Value,
) -> Value {
    let path = format!("/editions/{edition}/series/{series}");
    expect(200, u, "PUT", &path, bearer, Some(place)).await
}

/// Merge `from` into `into` as the Admin; `kind` is `series` or `authors`.
pub(crate) async fn merge_into(u: &Users, kind: &str, from: &str, into: &str) {
    let path = format!("/{kind}/{from}/merge");
    let body = json!({ "into": into });
    expect(200, u, "POST", &path, &u.admin, Some(body)).await;
}

/// The names suggested to Bob for `q`; `kind` is `series` or `authors`.
pub(crate) async fn suggested_names(u: &Users, kind: &str, q: &str) -> Value {
    let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let path = format!("/{kind}?q={q}");
    let found = expect(200, u, "GET", &path, &u.bob, None).await;
    let found = found.as_array().unwrap();
    found.iter().map(|entry| entry["name"].clone()).collect()
}

// ---- Tags --------------------------------------------------------------------

/// A new Tag, made by the Admin; returns its id. `is_mood` is sent only when
/// true, so that the other Tags take the API's default.
pub(crate) async fn create_tag(u: &Users, name: &str, spoiler: bool, mood: bool) -> String {
    let mut body = json!({ "name": name, "is_spoiler": spoiler, "color": "#aa00ff" });
    if mood {
        body["is_mood"] = json!(true);
    }
    id_in(&expect(201, u, "POST", "/tags", &u.admin, Some(body)).await)
}

// ---- Library Items, their Readings and Loans -----------------------------------

/// Add the Edition to `bearer`'s Library; returns the Library Item's id.
pub(crate) async fn add_to_library(
    u: &Users,
    bearer: &str,
    edition: impl Display,
    ownership: &str,
) -> String {
    let body = json!({ "edition_id": edition.to_string(), "ownership": ownership });
    id_in(&expect(201, u, "POST", "/me/library/items", bearer, Some(body)).await)
}

/// Add a new shared Edition to `bearer`'s Library; returns the Library Item's
/// id.
pub(crate) async fn add_new_to_library(
    u: &Users,
    bearer: &str,
    isbn13: &str,
    ownership: &str,
) -> String {
    let edition = shared_edition(&u.pool, isbn13, "A Book").await;
    add_to_library(u, bearer, edition, ownership).await
}

/// The Library Item as `bearer`'s own list of items shows it.
pub(crate) async fn own_item(u: &Users, bearer: &str, item: &str) -> Value {
    let items = expect(200, u, "GET", "/me/library/items", bearer, None).await;
    let found = items.as_array().unwrap().iter().find(|i| i["id"] == item);
    found
        .unwrap_or_else(|| panic!("no item {item} in {items}"))
        .clone()
}

/// A new Reading of the item; returns its id.
pub(crate) async fn create_reading(u: &Users, bearer: &str, item: &str, body: Value) -> String {
    let path = format!("/me/library/items/{item}/readings");
    id_in(&expect(201, u, "POST", &path, bearer, Some(body)).await)
}

/// Change a Reading, to finish it for example; returns the Reading.
pub(crate) async fn change_reading(
    u: &Users,
    bearer: &str,
    item: &str,
    reading: &str,
    change: Value,
) -> Value {
    let path = format!("/me/library/items/{item}/readings/{reading}");
    expect(200, u, "PATCH", &path, bearer, Some(change)).await
}

/// Log a position in a Reading.
pub(crate) async fn log_progress(
    u: &Users,
    bearer: &str,
    item: &str,
    reading: &str,
    position: i32,
    on: &str,
) {
    let path = format!("/me/library/items/{item}/readings/{reading}/progress");
    let body = json!({ "position": position, "on": on });
    expect(201, u, "POST", &path, bearer, Some(body)).await;
}

/// Start a Loan on `bearer`'s item; returns its id.
pub(crate) async fn lend(u: &Users, bearer: &str, item: &str, body: Value) -> String {
    let path = format!("/me/library/items/{item}/loans");
    id_in(&expect(201, u, "POST", &path, bearer, Some(body)).await)
}

/// Close a Loan of `bearer`'s, today.
pub(crate) async fn return_loan(u: &Users, bearer: &str, loan: &str) {
    let path = format!("/me/loans/{loan}/return");
    expect(200, u, "POST", &path, bearer, Some(json!({}))).await;
}

// ---- Meetings ------------------------------------------------------------------

/// A new Meeting with this body, announced by the Admin.
pub(crate) async fn create_meeting(u: &Users, body: Value) -> Value {
    expect(201, u, "POST", "/meetings", &u.admin, Some(body)).await
}

/// How many Meeting pushes were claimed.
pub(crate) async fn push_claims(u: &Users) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM meeting_push_claims")
        .fetch_one(&u.pool)
        .await
        .unwrap()
}

// ---- References of a Post or a Meeting -------------------------------------------

pub(crate) fn reference(kind: &str, id: &str) -> Value {
    json!({ "kind": kind, "id": id })
}

/// What tells the Reference cards of an answer apart: the kind and the id.
pub(crate) fn reference_cards(answer: &Value) -> Vec<(String, String)> {
    answer["references"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| {
            let kind = card["kind"].as_str().unwrap();
            let id = card[kind]["id"].as_str().unwrap();
            (kind.to_string(), id.to_string())
        })
        .collect()
}

/// These kinds and ids, as [`reference_cards`] gives them.
pub(crate) fn expected_cards(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(kind, id)| (kind.to_string(), id.to_string()))
        .collect()
}

// ---- Locks -----------------------------------------------------------------------

/// Wait until some statement on this test's database waits for a lock; `what`
/// names it, for when it never does.
pub(crate) async fn until_blocked(db: &PgPool, what: &str) {
    let waiting = "SELECT count(*) FROM pg_stat_activity
                   WHERE datname = current_database() AND wait_event_type = 'Lock'";
    for tries in 0.. {
        let blocked: i64 = sqlx::query_scalar(waiting).fetch_one(db).await.unwrap();
        if blocked > 0 {
            break;
        }
        assert!(tries < 500, "{what} never waited");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}
