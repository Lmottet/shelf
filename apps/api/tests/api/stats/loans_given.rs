//! Loans given to other Users: their count in the stats and the lender Badge.

use super::*;
use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

const STATS: &str = "/me/library/stats";

/// A paper book owned by Ann.
async fn owned(u: &Users) -> String {
    item(u, &u.ann, "physical", "owned").await
}

async fn to_bob(u: &Users, item: &str, started_on: &str) -> String {
    let bob = set_display_name(u, &u.bob, "Bob").await;
    lend(
        u,
        &u.ann,
        item,
        json!({ "borrower_id": bob, "started_on": started_on }),
    )
    .await
}

/// The lender names someone outside the app instead.
async fn to_name(u: &Users, loan: &str) {
    let path = format!("/me/loans/{loan}");
    let body = json!({ "name": "Bob" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200, "{body}");
}

/// Bob records the Loan instead: the same Loan given.
async fn from_ann(u: &Users, lent: &str, started_on: &str) -> String {
    let ann = set_display_name(u, &u.ann, "Ann").await;
    set_display_name(u, &u.bob, "Bob").await;
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    let mine = mine
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == lent)
        .unwrap();
    let body = json!({ "edition_id": mine["edition"]["id"], "ownership": "borrowed" });
    let (status, theirs) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.bob),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{theirs}");
    let path = format!("/me/library/items/{}/loans", theirs["id"].as_str().unwrap());
    let body = json!({ "lender_id": ann, "started_on": started_on });
    let (status, loan) = api(&u.app, "POST", &path, Some(&u.bob), Some(body)).await;
    assert_eq!(status, 201, "{loan}");
    loan["id"].as_str().unwrap().to_string()
}

async fn loans_given(u: &Users, path: &str) -> Value {
    let (status, body) = api(&u.app, "GET", path, Some(&u.ann), None).await;
    assert_eq!(status, 200, "{body}");
    body["loans_given"].clone()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_loan_to_a_user_counts_returned_or_not(pool: PgPool) {
    let u = cast(pool).await;
    assert_eq!(loans_given(&u, STATS).await, 0);
    let book = owned(&u).await;
    // The same book twice, the first time given back.
    let first = to_bob(&u, &book, "2025-11-01").await;
    return_loan(&u, &u.ann, &first).await;
    from_ann(&u, &book, "2026-02-01").await;
    // Neither a Loan to a name nor a book received is a Loan given.
    lend(&u, &u.ann, &owned(&u).await, json!({ "name": "Aunt Jo" })).await;
    let borrowed = item(&u, &u.ann, "physical", "borrowed").await;
    lend(&u, &u.ann, &borrowed, json!({ "name": "Town library" })).await;

    assert_eq!(loans_given(&u, STATS).await, 2);
    for (year, given) in [(2024, 0), (2025, 1), (2026, 1)] {
        let path = format!("{STATS}?year={year}");
        assert_eq!(loans_given(&u, &path).await, given, "{year}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_counts_on_its_start_date_else_the_paris_day_it_was_recorded(pool: PgPool) {
    let u = cast(pool).await;
    // Still 2025 in UTC, already 2026 in Paris.
    u.app.clock.set(datetime!(2025-12-31 23:30 UTC));
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    lend(&u, &u.ann, &owned(&u).await, json!({ "borrower_id": bob })).await;
    // Recorded in 2026 for a day in 2024.
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    to_bob(&u, &owned(&u).await, "2024-06-01").await;

    for (year, given) in [(2024, 1), (2025, 0), (2026, 1)] {
        let path = format!("{STATS}?year={year}");
        assert_eq!(loans_given(&u, &path).await, given, "{year}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_stops_counting_when_it_names_no_user_any_more(pool: PgPool) {
    let u = cast(pool).await;
    let first = to_bob(&u, &owned(&u).await, "2026-01-01").await;
    to_bob(&u, &owned(&u).await, "2026-01-02").await;
    assert_eq!(loans_given(&u, STATS).await, 2);

    to_name(&u, &first).await;
    assert_eq!(loans_given(&u, STATS).await, 1);

    let bob = set_display_name(&u, &u.bob, "Bob").await;
    sqlx::query("DELETE FROM users WHERE id = $1::uuid")
        .bind(bob)
        .execute(&u.pool)
        .await
        .unwrap();
    assert_eq!(loans_given(&u, STATS).await, 0);
}

fn lender(earned_on: &str) -> Value {
    json!([{ "key": "loans_given_5", "earned_on": earned_on, "year": null }])
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_fifth_loan_by_date_earns_the_lender_badge_until_one_borrower_is_taken_off(
    pool: PgPool,
) {
    let u = cast(pool).await;
    // Recorded out of date order: the fifth by date is not the fifth recorded.
    let mut loans = Vec::new();
    for on in ["2026-02-05", "2026-02-01", "2026-02-04", "2026-02-02"] {
        loans.push(to_bob(&u, &owned(&u).await, on).await);
    }
    lend(&u, &u.ann, &owned(&u).await, json!({ "name": "Aunt Jo" })).await;
    assert_eq!(badges(&u, &u.ann).await, json!([]));

    from_ann(&u, &owned(&u).await, "2026-02-03").await;
    assert_eq!(badges(&u, &u.ann).await, lender("2026-02-05"));

    to_name(&u, &loans[1]).await;
    assert_eq!(badges(&u, &u.ann).await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_dated_after_today_counts_but_earns_no_badge_yet(pool: PgPool) {
    let u = cast(pool).await;
    for on in ["2026-03-01", "2026-03-02", "2026-03-03", "2026-03-04"] {
        to_bob(&u, &owned(&u).await, on).await;
    }
    // No request can date a Loan ahead: an earlier release could.
    let ahead = owned(&u).await;
    u.app.clock.set(datetime!(2026-03-11 12:00 UTC));
    to_bob(&u, &ahead, "2026-03-11").await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    assert_eq!(loans_given(&u, "/me/library/stats?year=2026").await, 5);
    assert_eq!(badges(&u, &u.ann).await, json!([]));

    u.app.clock.set(datetime!(2026-03-11 12:00 UTC));
    assert_eq!(badges(&u, &u.ann).await, lender("2026-03-11"));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn others_see_loans_given_and_the_badge_of_a_visible_library_only(pool: PgPool) {
    let u = cast(pool).await;
    for day in 1..=5 {
        to_bob(&u, &owned(&u).await, &format!("2026-01-0{day}")).await;
    }
    let stats = library_path(&u, &u.ann, "stats").await;
    let viewed = library_path(&u, &u.ann, "badges").await;
    for path in [&stats, &viewed] {
        let (status, _) = api(&u.app, "GET", path, None, None).await;
        assert_eq!(status, 401, "{path}");
    }

    let (status, seen) = api(&u.app, "GET", &stats, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["loans_given"], 5);
    let (status, seen) = api(&u.app, "GET", &viewed, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{seen}");
    assert_eq!(seen["badges"], lender("2026-01-05"));
}
