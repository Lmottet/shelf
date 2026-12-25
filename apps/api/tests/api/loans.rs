//! Loans to a name: lent from an owned item, received on a borrowed one.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

/// An item of `bearer`'s own on a new shared Edition.
async fn item(u: &Users, bearer: &str, isbn13: &str, ownership: &str) -> String {
    let edition = shared_edition(&u.pool, isbn13, "A Book").await;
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

async fn start(u: &Users, bearer: Option<&str>, item: &str, body: Value) -> (u16, Value) {
    let path = format!("/me/library/items/{item}/loans");
    api(&u.app, "POST", &path, bearer, Some(body)).await
}

async fn lend(u: &Users, item: &str, body: Value) -> String {
    let (status, loan) = start(u, Some(&u.ann), item, body).await;
    assert_eq!(status, 201, "{loan}");
    loan["id"].as_str().unwrap().to_string()
}

async fn give_back(u: &Users, bearer: Option<&str>, loan: &str, body: Value) -> (u16, Value) {
    let path = format!("/me/loans/{loan}/return");
    api(&u.app, "POST", &path, bearer, Some(body)).await
}

async fn edit(u: &Users, bearer: Option<&str>, loan: &str, body: Value) -> (u16, Value) {
    api(
        &u.app,
        "PATCH",
        &format!("/me/loans/{loan}"),
        bearer,
        Some(body),
    )
    .await
}

async fn delete(u: &Users, bearer: Option<&str>, loan: &str) -> (u16, Value) {
    api(&u.app, "DELETE", &format!("/me/loans/{loan}"), bearer, None).await
}

async fn loans_of(u: &Users, item: &str) -> Value {
    let path = format!("/me/library/items/{item}/loans");
    let (status, list) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{list}");
    list
}

async fn own_loans(u: &Users, bearer: &str) -> Value {
    let (status, list) = api(&u.app, "GET", "/me/loans", Some(bearer), None).await;
    assert_eq!(status, 200, "{list}");
    list
}

async fn change_ownership(u: &Users, item: &str, body: Value) -> (u16, Value) {
    let path = format!("/me/library/items/{item}");
    api(&u.app, "PATCH", &path, Some(&u.ann), Some(body)).await
}

fn names(loans: &Value) -> Vec<&str> {
    let loans = loans.as_array().unwrap();
    loans.iter().map(|l| l["name"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_owned_item_is_lent_and_a_borrowed_one_records_who_it_came_from(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let body = json!({ "name": "  Aunt Jo ", "started_on": "2026-01-05" });
    let (status, loan) = start(&u, Some(&u.ann), &owned, body).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(loan["direction"], "lent");
    assert_eq!(loan["name"], "Aunt Jo");
    assert_eq!(loan["borrower"], Value::Null);
    assert_eq!(loan["library_item_id"], owned.as_str());
    assert_eq!(loan["edition"]["title"], "A Book");
    assert_eq!(loan["started_on"], "2026-01-05");
    assert_eq!(loan["returned_on"], Value::Null);
    assert_eq!(loans_of(&u, &owned).await, json!([loan]));
    assert_eq!(own_loans(&u, &u.ann).await, json!([loan]));
    assert_eq!(own_loans(&u, &u.bob).await, json!([]));

    let borrowed = item(&u, &u.ann, "9780306406157", "borrowed").await;
    let (status, loan) = start(&u, Some(&u.ann), &borrowed, json!({ "name": "Library" })).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(loan["direction"], "received");
    assert_eq!(loan["started_on"], Value::Null);

    let wished = item(&u, &u.ann, "9780131103627", "wishlist").await;
    let (status, problem) = start(&u, Some(&u.ann), &wished, json!({ "name": "Jo" })).await;
    assert_eq!(
        (status, &problem["code"]),
        (409, &json!("loan_needs_ownership"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bad_name_a_borrower_id_or_an_unknown_field_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let long = "x".repeat(101);
    for body in [
        json!({}),
        json!({ "name": "  " }),
        json!({ "name": long }),
        json!({ "name": "Jo\nDoe" }),
        json!({ "name": "Jo", "borrower_id": uuid::Uuid::now_v7() }),
        json!({ "borrower_id": uuid::Uuid::now_v7() }),
        json!({ "name": "Jo", "returned_on": "2026-01-01" }),
        json!({ "name": "Jo", "started_on": "01/02/2026" }),
    ] {
        let (status, problem) = start(&u, Some(&u.ann), &owned, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }
    assert_eq!(loans_of(&u, &owned).await, json!([]));
    lend(&u, &owned, json!({ "name": "é".repeat(100) })).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_loan_is_open_at_a_time_and_the_history_keeps_both(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let first = lend(&u, &owned, json!({ "name": "First" })).await;
    let (status, problem) = start(&u, Some(&u.ann), &owned, json!({ "name": "Second" })).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    let (status, _) = give_back(&u, Some(&u.ann), &first, json!({})).await;
    assert_eq!(status, 200);
    let second = lend(&u, &owned, json!({ "name": "Second" })).await;
    assert_eq!(names(&loans_of(&u, &owned).await), ["Second", "First"]);

    // Open first, then the latest return.
    let other = item(&u, &u.ann, "9780306406157", "owned").await;
    let third = lend(&u, &other, json!({ "name": "Third" })).await;
    let back = json!({ "returned_on": "2020-01-01" });
    assert_eq!(give_back(&u, Some(&u.ann), &third, back).await.0, 200);
    assert_eq!(
        names(&own_loans(&u, &u.ann).await),
        ["Second", "First", "Third"]
    );
    assert_eq!(give_back(&u, Some(&u.ann), &second, json!({})).await.0, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_return_is_dated_today_in_paris_unless_told_otherwise(pool: PgPool) {
    let u = users(pool).await;
    // Already the 11th in Paris.
    u.app.clock.set(datetime!(2026-01-10 23:30 UTC));
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let body = json!({ "name": "Jo", "started_on": "2026-01-05" });
    let loan = lend(&u, &owned, body).await;
    for date in ["2026-01-04", "2026-01-12"] {
        let (status, problem) =
            give_back(&u, Some(&u.ann), &loan, json!({ "returned_on": date })).await;
        assert_eq!(status, 422, "{date} {problem}");
    }
    let (status, returned) = give_back(&u, Some(&u.ann), &loan, json!({})).await;
    assert_eq!(status, 200, "{returned}");
    assert_eq!(returned["returned_on"], "2026-01-11");
    assert_eq!(returned["name"], "Jo");
    // Already returned, whatever the date given.
    let (status, problem) = give_back(
        &u,
        Some(&u.ann),
        &loan,
        json!({ "returned_on": "2030-01-01" }),
    )
    .await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_returned")));

    // A start still to come leaves no date to return it on today.
    let ahead = lend(
        &u,
        &owned,
        json!({ "name": "Jo", "started_on": "2026-02-01" }),
    )
    .await;
    assert_eq!(give_back(&u, Some(&u.ann), &ahead, json!({})).await.0, 422);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_is_edited_reopened_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let first = lend(
        &u,
        &owned,
        json!({ "name": "Jo", "started_on": "2026-01-05" }),
    )
    .await;
    let body = json!({ "name": " Joe ", "started_on": "2026-01-02", "returned_on": "2026-02-01" });
    let (status, loan) = edit(&u, Some(&u.ann), &first, body).await;
    assert_eq!(status, 200, "{loan}");
    assert_eq!(loan["name"], "Joe");
    assert_eq!(loan["started_on"], "2026-01-02");
    assert_eq!(loan["returned_on"], "2026-02-01");
    // Absent fields stay; null clears a date.
    let (status, loan) = edit(&u, Some(&u.ann), &first, json!({ "started_on": null })).await;
    assert_eq!(status, 200, "{loan}");
    assert_eq!(loan["started_on"], Value::Null);
    assert_eq!(loan["returned_on"], "2026-02-01");
    for body in [
        json!({ "name": null }),
        json!({ "name": "" }),
        json!({ "borrower_id": uuid::Uuid::now_v7() }),
        json!({ "returned_on": "2026-03-11" }),
        json!({ "started_on": "2026-02-02" }),
        json!({ "direction": "received" }),
    ] {
        let (status, problem) = edit(&u, Some(&u.ann), &first, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }

    let second = lend(&u, &owned, json!({ "name": "Sam" })).await;
    let reopen = json!({ "returned_on": null });
    let (status, problem) = edit(&u, Some(&u.ann), &first, reopen.clone()).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    // Clearing the date of an open Loan changes nothing.
    assert_eq!(edit(&u, Some(&u.ann), &second, reopen.clone()).await.0, 200);
    assert_eq!(delete(&u, Some(&u.ann), &second).await.0, 204);
    assert_eq!(delete(&u, Some(&u.ann), &second).await.0, 404);
    let (status, loan) = edit(&u, Some(&u.ann), &first, reopen).await;
    assert_eq!(status, 200, "{loan}");
    assert_eq!(loan["returned_on"], Value::Null);
    assert_eq!(names(&loans_of(&u, &owned).await), ["Joe"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_open_loan_holds_the_ownership_and_a_reopen_needs_it(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &owned, json!({ "name": "Jo" })).await;
    for to in ["borrowed", "wishlist"] {
        let body = json!({ "ownership": to, "rating": 4 });
        let (status, problem) = change_ownership(&u, &owned, body).await;
        assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    }
    // The same value again is no change, and other fields still change.
    let body = json!({ "ownership": "owned", "notes": "n" });
    let (status, changed) = change_ownership(&u, &owned, body).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(
        changed["rating"],
        Value::Null,
        "the refused PATCHes wrote nothing"
    );

    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);
    let (status, _) = change_ownership(&u, &owned, json!({ "ownership": "borrowed" })).await;
    assert_eq!(status, 200);
    let reopen = json!({ "returned_on": null });
    let (status, problem) = edit(&u, Some(&u.ann), &loan, reopen).await;
    assert_eq!(
        (status, &problem["code"]),
        (409, &json!("loan_needs_ownership"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn items_say_they_are_lent_and_a_viewer_learns_nothing_else(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let borrowed = item(&u, &u.ann, "9780306406157", "borrowed").await;
    let (status, library) = api(
        &u.app,
        "PATCH",
        "/me/library",
        Some(&u.ann),
        Some(json!({ "visibility": "visible" })),
    )
    .await;
    assert_eq!(status, 200, "{library}");
    let path = format!("/libraries/{}", library["id"].as_str().unwrap());

    let lent = |items: &Value| -> Vec<bool> {
        let items = items.as_array().unwrap();
        items.iter().map(|i| i["lent"].as_bool().unwrap()).collect()
    };
    let loan = lend(
        &u,
        &owned,
        json!({ "name": "Secret Person", "started_on": "2020-05-05" }),
    )
    .await;
    lend(&u, &borrowed, json!({ "name": "Other Person" })).await;

    // A received Loan does not make an item lent.
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(lent(&mine), [true, false]);
    let (status, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(lent(&view["items"]), [true, false]);
    let text = view.to_string();
    for secret in ["Secret Person", "Other Person", "2020-05-05", loan.as_str()] {
        assert!(!text.contains(secret), "{secret} reached a viewer: {text}");
    }

    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(lent(&mine), [false, false]);
    let (_, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(lent(&view["items"]), [false, false]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_the_item_deletes_its_loans(pool: PgPool) {
    let u = users(pool.clone()).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    lend(&u, &owned, json!({ "name": "Jo" })).await;
    let path = format!("/me/library/items/{owned}");
    assert_eq!(
        api(&u.app, "DELETE", &path, Some(&u.ann), None).await.0,
        204
    );
    assert_eq!(own_loans(&u, &u.ann).await, json!([]));
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM loans")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_item_or_loan_is_not_found_even_for_an_admin(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &owned, json!({ "name": "Jo" })).await;
    for who in [&u.bob, &u.admin] {
        let who = Some(who.as_str());
        assert_eq!(start(&u, who, &owned, json!({ "name": "Me" })).await.0, 404);
        let path = format!("/me/library/items/{owned}/loans");
        assert_eq!(api(&u.app, "GET", &path, who, None).await.0, 404);
        assert_eq!(edit(&u, who, &loan, json!({ "name": "Me" })).await.0, 404);
        assert_eq!(give_back(&u, who, &loan, json!({})).await.0, 404);
        assert_eq!(delete(&u, who, &loan).await.0, 404);
    }
    assert_eq!(own_loans(&u, &u.admin).await, json!([]));
    assert_eq!(loans_of(&u, &owned).await[0]["returned_on"], Value::Null);
    assert_eq!(names(&loans_of(&u, &owned).await), ["Jo"]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn loans_need_a_login(pool: PgPool) {
    let u = users(pool).await;
    let owned = item(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &owned, json!({ "name": "Jo" })).await;
    let path = format!("/me/library/items/{owned}/loans");
    assert_eq!(
        start(&u, None, &owned, json!({ "name": "Jo" })).await.0,
        401
    );
    assert_eq!(api(&u.app, "GET", &path, None, None).await.0, 401);
    assert_eq!(api(&u.app, "GET", "/me/loans", None, None).await.0, 401);
    assert_eq!(edit(&u, None, &loan, json!({})).await.0, 401);
    assert_eq!(give_back(&u, None, &loan, json!({})).await.0, 401);
    assert_eq!(delete(&u, None, &loan).await.0, 401);
}
