//! Loans, to a name or to a User: lent from an owned item, received on a
//! borrowed one.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;

async fn start(u: &Users, bearer: Option<&str>, item: &str, body: Value) -> (u16, Value) {
    let path = format!("/me/library/items/{item}/loans");
    api(&u.app, "POST", &path, bearer, Some(body)).await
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
    loans
        .iter()
        .map(|l| l["other"]["name"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_owned_item_is_lent_and_a_borrowed_one_records_who_it_came_from(pool: PgPool) {
    let u = users(pool).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let body = json!({ "name": "  Aunt Jo ", "started_on": "2026-01-05" });
    let (status, loan) = start(&u, Some(&u.ann), &owned, body).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(loan["way"], "lent");
    assert_eq!(loan["other"], json!({ "kind": "name", "name": "Aunt Jo" }));
    assert_eq!(loan["library_item_id"], owned.as_str());
    assert_eq!(loan["edition"]["title"], "A Book");
    assert_eq!(loan["started_on"], "2026-01-05");
    assert_eq!(loan["returned_on"], Value::Null);
    assert_eq!(loans_of(&u, &owned).await, json!([loan]));
    assert_eq!(own_loans(&u, &u.ann).await, json!([loan]));
    assert_eq!(own_loans(&u, &u.bob).await, json!([]));

    let borrowed = add_new_to_library(&u, &u.ann, "9780306406157", "borrowed").await;
    let (status, loan) = start(&u, Some(&u.ann), &borrowed, json!({ "name": "Library" })).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(loan["way"], "borrowed");
    assert_eq!(loan["started_on"], Value::Null);

    let wished = add_new_to_library(&u, &u.ann, "9780131103627", "wishlist").await;
    let (status, problem) = start(&u, Some(&u.ann), &wished, json!({ "name": "Jo" })).await;
    assert_eq!(
        (status, &problem["code"]),
        (409, &json!("loan_needs_ownership"))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_bad_name_a_borrower_id_or_an_unknown_field_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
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
    lend(&u, &u.ann, &owned, json!({ "name": "é".repeat(100) })).await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_loan_is_open_at_a_time_and_the_history_keeps_both(pool: PgPool) {
    let u = users(pool).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let first = lend(&u, &u.ann, &owned, json!({ "name": "First" })).await;
    let (status, problem) = start(&u, Some(&u.ann), &owned, json!({ "name": "Second" })).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    let (status, _) = give_back(&u, Some(&u.ann), &first, json!({})).await;
    assert_eq!(status, 200);
    let second = lend(&u, &u.ann, &owned, json!({ "name": "Second" })).await;
    assert_eq!(names(&loans_of(&u, &owned).await), ["Second", "First"]);

    // Open first, then the latest return.
    let other = add_new_to_library(&u, &u.ann, "9780306406157", "owned").await;
    let third = lend(&u, &u.ann, &other, json!({ "name": "Third" })).await;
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
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let body = json!({ "name": "Jo", "started_on": "2026-01-05" });
    let loan = lend(&u, &u.ann, &owned, body).await;
    for date in ["2026-01-04", "2026-01-12"] {
        let (status, problem) =
            give_back(&u, Some(&u.ann), &loan, json!({ "returned_on": date })).await;
        assert_eq!(status, 422, "{date} {problem}");
    }
    let (status, returned) = give_back(&u, Some(&u.ann), &loan, json!({})).await;
    assert_eq!(status, 200, "{returned}");
    assert_eq!(returned["returned_on"], "2026-01-11");
    assert_eq!(returned["other"]["name"], "Jo");
    // Already returned, whatever the date given.
    let (status, problem) = give_back(
        &u,
        Some(&u.ann),
        &loan,
        json!({ "returned_on": "2030-01-01" }),
    )
    .await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_returned")));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_cannot_start_after_today_in_paris(pool: PgPool) {
    let db = pool.clone();
    let u = users(pool).await;
    // Already the 11th in Paris.
    u.app.clock.set(datetime!(2026-01-10 23:30 UTC));
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let path = format!("/me/library/items/{owned}/loans");
    let body = json!({ "name": "Jo", "started_on": "2026-01-12" });
    let (status, problem) = api(&u.app, "POST", &path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 422, "{problem}");

    let loan = lend(
        &u,
        &u.ann,
        &owned,
        json!({ "name": "Jo", "started_on": "2026-01-11" }),
    )
    .await;
    let body = json!({ "started_on": "2026-01-12" });
    let (status, problem) = edit(&u, Some(&u.ann), &loan, body).await;
    assert_eq!(status, 422, "{problem}");

    // One already stored stays through other edits.
    sqlx::query("UPDATE loans SET started_on = '2026-02-01'")
        .execute(&db)
        .await
        .unwrap();
    let (status, edited) = edit(&u, Some(&u.ann), &loan, json!({ "name": "Joe" })).await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["started_on"], "2026-02-01");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_is_edited_reopened_and_deleted(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let first = lend(
        &u,
        &u.ann,
        &owned,
        json!({ "name": "Jo", "started_on": "2026-01-05" }),
    )
    .await;
    let body = json!({ "name": " Joe ", "started_on": "2026-01-02", "returned_on": "2026-02-01" });
    let (status, loan) = edit(&u, Some(&u.ann), &first, body).await;
    assert_eq!(status, 200, "{loan}");
    assert_eq!(loan["other"]["name"], "Joe");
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

    let second = lend(&u, &u.ann, &owned, json!({ "name": "Sam" })).await;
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
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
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
async fn items_say_whether_they_are_lent_to_their_owner_and_to_a_viewer(pool: PgPool) {
    let u = users(pool).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let borrowed = add_new_to_library(&u, &u.ann, "9780306406157", "borrowed").await;
    let (_, library) = api(&u.app, "GET", "/me/library", Some(&u.ann), None).await;
    let path = format!("/libraries/{}", library["id"].as_str().unwrap());

    let lent = |items: &Value| -> Vec<bool> {
        let items = items.as_array().unwrap();
        items.iter().map(|i| i["lent"].as_bool().unwrap()).collect()
    };
    let loan = lend(
        &u,
        &u.ann,
        &owned,
        json!({ "name": "One Person", "started_on": "2020-05-05" }),
    )
    .await;
    lend(&u, &u.ann, &borrowed, json!({ "name": "Other Person" })).await;

    // A received Loan does not make an item lent.
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(lent(&mine), [true, false]);
    let (status, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(lent(&view["items"]), [true, false]);

    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.ann), None).await;
    assert_eq!(lent(&mine), [false, false]);
    let (_, view) = api(&u.app, "GET", &path, Some(&u.bob), None).await;
    assert_eq!(lent(&view["items"]), [false, false]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_the_item_deletes_its_loans(pool: PgPool) {
    let u = users(pool.clone()).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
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
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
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
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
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

async fn borrowed(u: &Users, bearer: &str) -> Value {
    let (status, list) = api(&u.app, "GET", "/me/loans/borrowed", Some(bearer), None).await;
    assert_eq!(status, 200, "{list}");
    list
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_named_on_a_loan_gets_nothing_else_of_the_lenders_item_with_it(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let body = json!({ "rating": 4, "notes": "Secret note" });
    assert_eq!(change_ownership(&u, &owned, body).await.0, 200);

    let body = json!({ "borrower_id": bob, "started_on": "2026-01-05" });
    let (status, loan) = start(&u, Some(&u.ann), &owned, body).await;
    assert_eq!(status, 201, "{loan}");
    let to_bob = json!({ "kind": "user", "id": bob, "display_name": "Bob" });
    assert_eq!(loan["other"], to_bob);
    assert_eq!(own_loans(&u, &u.ann).await, json!([loan]));

    let list = borrowed(&u, &u.bob).await;
    assert_eq!(
        list,
        json!([{
            "id": loan["id"],
            "way": "borrowed",
            "is_own": false,
            "library_item_id": null,
            "edition": loan["edition"],
            "other": { "kind": "user", "id": ann, "display_name": "Ann" },
            "started_on": "2026-01-05",
            "returned_on": null,
        }])
    );
    let text = list.to_string();
    for hidden in ["Secret note", "rating", owned.as_str()] {
        assert!(
            !text.contains(hidden),
            "{hidden} reached the borrower: {text}"
        );
    }
    // Nothing appears in the borrower's Library, and the list is theirs alone.
    let (_, mine) = api(&u.app, "GET", "/me/library/items", Some(&u.bob), None).await;
    assert_eq!(mine, json!([]));
    assert_eq!(own_loans(&u, &u.bob).await, json!([]));
    assert_eq!(borrowed(&u, &u.ann).await, json!([]));
    assert_eq!(borrowed(&u, &u.admin).await, json!([]));
    let (status, _) = api(&u.app, "GET", "/me/loans/borrowed", None, None).await;
    assert_eq!(status, 401);

    set_display_name(&u, &u.ann, "Annie").await;
    set_display_name(&u, &u.bob, "Bobby").await;
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["other"]["display_name"],
        "Annie"
    );
    assert_eq!(
        own_loans(&u, &u.ann).await[0]["other"]["display_name"],
        "Bobby"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_lender_without_a_display_name_and_a_manual_edition(pool: PgPool) {
    let u = users(pool).await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let edition = json!({ "title": "Home made", "format": "physical", "isbn13": "9780140328721" });
    let (status, edition) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(edition)).await;
    assert_eq!(status, 201, "{edition}");
    let body = json!({ "edition_id": edition["id"], "ownership": "owned" });
    let (status, owned) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{owned}");
    let owned = owned["id"].as_str().unwrap();
    let (status, loan) = start(&u, Some(&u.ann), owned, json!({ "borrower_id": bob })).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(loan["edition"]["isbn13"], "9780140328721");

    let list = borrowed(&u, &u.bob).await;
    assert_eq!(list[0]["edition"]["title"], "Home made");
    assert_eq!(list[0]["edition"]["isbn13"], "9780140328721");
    assert_eq!(list[0]["other"]["display_name"], Value::Null);
}

/// Ann and Bob with their names and ids, and a third User, Cat.
async fn three_named(u: &Users) -> (String, String, String, String) {
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let ann = set_display_name(u, &u.ann, "Ann").await;
    let bob = set_display_name(u, &u.bob, "Bob").await;
    let cat_id = set_display_name(u, &cat, "Cat").await;
    (ann, bob, cat_id, cat)
}

async fn add_borrowed(u: &Users, bearer: Option<&str>, loan: &str) -> (u16, Value) {
    let path = format!("/me/loans/{loan}/borrowed-item");
    api(&u.app, "POST", &path, bearer, None).await
}

/// Add the lent Edition to the borrower's Library, and say the item's id.
async fn take(u: &Users, bearer: &str, loan: &str) -> String {
    let (status, item) = add_borrowed(u, Some(bearer), loan).await;
    assert!(status == 200 || status == 201, "{status} {item}");
    item["id"].as_str().unwrap().to_string()
}

async fn reown(u: &Users, bearer: &str, item: &str, ownership: &str) -> (u16, Value) {
    let path = format!("/me/library/items/{item}");
    let body = json!({ "ownership": ownership });
    api(&u.app, "PATCH", &path, Some(bearer), Some(body)).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn naming_yourself_nobody_or_a_nameless_user_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let (_, me) = api(&u.app, "GET", "/me", Some(&u.admin), None).await;
    let nameless = me["id"].clone();
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let borrowed_item = add_new_to_library(&u, &u.ann, "9780306406157", "borrowed").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
    let other = add_new_to_library(&u, &u.ann, "9780131103627", "owned").await;
    for borrower in [json!(ann), json!(uuid::Uuid::now_v7()), nameless] {
        let body = json!({ "borrower_id": borrower });
        let (status, problem) = start(&u, Some(&u.ann), &other, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
        let (status, problem) = edit(&u, Some(&u.ann), &loan, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }
    for body in [
        json!({ "borrower_id": null }),
        json!({ "borrower_id": bob, "name": "Jo" }),
    ] {
        let (status, problem) = edit(&u, Some(&u.ann), &loan, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }
    let body = json!({ "borrower_id": bob });
    let (status, problem) = start(&u, Some(&u.ann), &borrowed_item, body.clone()).await;
    assert_eq!(status, 422, "{problem}");
    let received = lend(&u, &u.ann, &borrowed_item, json!({ "name": "Jo" })).await;
    let (status, problem) = edit(&u, Some(&u.ann), &received, body).await;
    assert_eq!(status, 422, "{problem}");
    assert_eq!(borrowed(&u, &u.bob).await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn changing_the_counterparty_moves_the_loan_and_unlinks(pool: PgPool) {
    let u = users(pool).await;
    let (_, bob, cat_id, cat) = three_named(&u).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;

    let (status, changed) = edit(&u, Some(&u.ann), &loan, json!({ "borrower_id": bob })).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["other"]["kind"], "user");
    assert_eq!(changed["other"]["display_name"], "Bob");
    let theirs = take(&u, &u.bob, &loan).await;
    // The same User again, and other fields, keep the link.
    let body = json!({ "borrower_id": bob, "started_on": "2020-01-01" });
    assert_eq!(edit(&u, Some(&u.ann), &loan, body).await.0, 200);
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["library_item_id"],
        theirs.as_str()
    );

    let (status, changed) = edit(&u, Some(&u.ann), &loan, json!({ "borrower_id": cat_id })).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(borrowed(&u, &u.bob).await, json!([]));
    assert_eq!(borrowed(&u, &cat).await[0]["library_item_id"], Value::Null);

    let (status, changed) = edit(&u, Some(&u.ann), &loan, json!({ "name": "Jo" })).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["other"], json!({ "kind": "name", "name": "Jo" }));
    assert_eq!(borrowed(&u, &cat).await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_borrower_marks_it_returned_and_cannot_change_who_it_names(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let (_, bob, _, cat) = three_named(&u).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;

    for who in [&cat, &u.admin] {
        let who = Some(who.as_str());
        assert_eq!(start(&u, who, &owned, json!({ "name": "Me" })).await.0, 404);
        let path = format!("/me/library/items/{owned}/loans");
        assert_eq!(api(&u.app, "GET", &path, who, None).await.0, 404);
        assert_eq!(edit(&u, who, &loan, json!({ "name": "Me" })).await.0, 404);
        assert_eq!(give_back(&u, who, &loan, json!({})).await.0, 404);
        assert_eq!(delete(&u, who, &loan).await.0, 404);
    }
    let bearer = Some(u.bob.as_str());
    assert_eq!(
        edit(&u, bearer, &loan, json!({ "name": "Me" })).await.0,
        422
    );
    let path = format!("/me/library/items/{owned}/loans");
    assert_eq!(api(&u.app, "GET", &path, bearer, None).await.0, 404);

    let (status, returned) = give_back(&u, bearer, &loan, json!({})).await;
    assert_eq!(status, 200, "{returned}");
    assert_eq!(returned["returned_on"], "2026-03-10");
    assert_eq!(returned["other"]["display_name"], "Ann");
    assert_eq!(borrowed(&u, &u.bob).await, json!([returned]));
    assert_eq!(own_loans(&u, &u.ann).await[0]["returned_on"], "2026-03-10");
    let (status, problem) = give_back(&u, bearer, &loan, json!({})).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_returned")));

    // Open ones come first.
    let other = add_new_to_library(&u, &u.ann, "9780306406157", "owned").await;
    let open = lend(&u, &u.ann, &other, json!({ "borrower_id": bob })).await;
    let list = borrowed(&u, &u.bob).await;
    assert_eq!(
        [&list[0]["id"], &list[1]["id"]],
        [&json!(open), &json!(loan)]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_reopen_unlinks_an_item_that_no_longer_qualifies(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let theirs = take(&u, &u.bob, &loan).await;
    let back = || give_back(&u, Some(&u.ann), &loan, json!({}));
    let reopen = || edit(&u, Some(&u.ann), &loan, json!({ "returned_on": null }));
    let linked = || async { borrowed(&u, &u.bob).await[0]["library_item_id"].clone() };

    assert_eq!(back().await.0, 200);
    assert_eq!(reopen().await.0, 200);
    assert_eq!(linked().await, theirs.as_str(), "still borrowed");
    // A whole form sent back names the same borrower again.
    let whole = || {
        let body = json!({ "borrower_id": bob, "returned_on": null });
        edit(&u, Some(&u.ann), &loan, body)
    };
    assert_eq!(back().await.0, 200);
    assert_eq!(whole().await.0, 200);
    assert_eq!(linked().await, theirs.as_str(), "still borrowed");

    // Borrowed again from someone else meanwhile.
    assert_eq!(back().await.0, 200);
    let (status, _) = start(&u, Some(&u.bob), &theirs, json!({ "name": "Library" })).await;
    assert_eq!(status, 201);
    assert_eq!(whole().await.0, 200);
    assert_eq!(linked().await, Value::Null);

    // Bought meanwhile: the lender is not told.
    assert_eq!(back().await.0, 200);
    let (_, list) = api(&u.app, "GET", "/me/loans", Some(&u.bob), None).await;
    let received = list[0]["id"].as_str().unwrap().to_string();
    assert_eq!(
        give_back(&u, Some(&u.bob), &received, json!({})).await.0,
        200
    );
    assert_eq!(take(&u, &u.bob, &loan).await, theirs);
    assert_eq!(reown(&u, &u.bob, &theirs, "owned").await.0, 200);
    assert_eq!(reopen().await.0, 200);
    assert_eq!(linked().await, Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_removed_borrower_stays_in_the_history_by_name(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let cat_id = set_display_name(&u, &cat, "Cat").await;
    let first = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let second = add_new_to_library(&u, &u.ann, "9780306406157", "owned").await;
    let loan = lend(&u, &u.ann, &first, json!({ "borrower_id": bob })).await;
    take(&u, &u.bob, &loan).await;
    lend(&u, &u.ann, &second, json!({ "borrower_id": cat_id })).await;

    // By operator SQL, and through the Admin's route.
    sqlx::query("DELETE FROM users WHERE id = $1::uuid")
        .bind(&bob)
        .execute(&u.pool)
        .await
        .unwrap();
    let path = format!("/users/{cat_id}");
    assert_eq!(
        api(&u.app, "DELETE", &path, Some(&u.admin), None).await.0,
        204
    );

    for (item, name) in [(&first, "Bob"), (&second, "Cat")] {
        let loans = loans_of(&u, item).await;
        let other = json!({ "kind": "name", "name": name });
        assert_eq!(loans[0]["other"], other, "{loans}");
        assert_eq!(loans[0]["returned_on"], Value::Null);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrower_adds_the_lent_edition_as_borrowed(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;

    let (status, added) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!(status, 201, "{added}");
    assert_eq!(added["ownership"], "borrowed");
    assert_eq!(added["edition"]["title"], "A Book");
    let theirs = added["id"].as_str().unwrap();
    assert_eq!(borrowed(&u, &u.bob).await[0]["library_item_id"], theirs);
    assert_eq!(own_item(&u, &u.bob, theirs).await, added);
    // A retry answers with the same item, whatever it has become.
    let (status, again) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!((status, again), (200, added.clone()));

    // A returned Loan can still be recorded: the item is already there.
    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);
    let second = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    assert_eq!(give_back(&u, Some(&u.ann), &second, json!({})).await.0, 200);
    let (status, linked) = add_borrowed(&u, Some(&u.bob), &second).await;
    assert_eq!(status, 200, "{linked}");
    assert_eq!(linked["id"], theirs);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_wishlist_item_turns_borrowed_and_keeps_what_was_written(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let edition = borrowed(&u, &u.bob).await[0]["edition"]["id"].clone();
    let body = json!({ "edition_id": edition, "ownership": "wishlist" });
    let (status, wished) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.bob),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{wished}");
    let wished = wished["id"].as_str().unwrap();
    let path = format!("/me/library/items/{wished}");
    let body = json!({ "rating": 5, "notes": "Wanted" });
    assert_eq!(
        api(&u.app, "PATCH", &path, Some(&u.bob), Some(body))
            .await
            .0,
        200
    );
    let body = json!({ "name": "Cosy", "is_spoiler": false, "color": "#aa00ff" });
    let (status, tag) = api(&u.app, "POST", "/tags", Some(&u.admin), Some(body)).await;
    assert_eq!(status, 201, "{tag}");
    let tag_path = format!("{path}/tags/{}", tag["id"].as_str().unwrap());
    assert_eq!(
        api(&u.app, "PUT", &tag_path, Some(&u.bob), None).await.0,
        200
    );
    let before = own_item(&u, &u.bob, wished).await;

    let (status, turned) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!(status, 200, "{turned}");
    let mut expected = before;
    expected["ownership"] = json!("borrowed");
    assert_eq!(turned, expected);
    assert_eq!(borrowed(&u, &u.bob).await[0]["library_item_id"], wished);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_owned_copy_or_a_book_from_elsewhere_refuses_the_add_of_any_edition(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let edition = borrowed(&u, &u.bob).await[0]["edition"]["id"].clone();
    let body = json!({ "edition_id": edition, "ownership": "owned" });
    let (status, mine) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.bob),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{mine}");
    let mine = mine["id"].as_str().unwrap();

    let (status, problem) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!((status, &problem["code"]), (409, &json!("already_owned")));
    assert_eq!(own_item(&u, &u.bob, mine).await["ownership"], "owned");

    // Borrowed from elsewhere at the moment.
    assert_eq!(reown(&u, &u.bob, mine, "borrowed").await.0, 200);
    let (status, received) = start(&u, Some(&u.bob), mine, json!({ "name": "Library" })).await;
    assert_eq!(status, 201, "{received}");
    let (status, problem) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["library_item_id"],
        Value::Null
    );

    let body = json!({ "title": "Home made", "format": "physical" });
    let (status, manual) = api(&u.app, "POST", "/editions", Some(&u.ann), Some(body)).await;
    assert_eq!(status, 201, "{manual}");
    let body = json!({ "edition_id": manual["id"], "ownership": "owned" });
    let (status, homemade) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{homemade}");
    let homemade = homemade["id"].as_str().unwrap();
    let loan = lend(&u, &u.ann, homemade, json!({ "borrower_id": bob })).await;
    let (status, problem) = add_borrowed(&u, Some(&u.bob), &loan).await;
    assert_eq!(status, 201, "{problem}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_linked_item_stays_borrowed_while_the_loan_is_open(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let theirs = take(&u, &u.bob, &loan).await;

    for to in ["owned", "wishlist"] {
        let (status, problem) = reown(&u, &u.bob, &theirs, to).await;
        assert_eq!(
            (status, &problem["code"]),
            (409, &json!("loan_open")),
            "{to}"
        );
    }
    assert_eq!(reown(&u, &u.bob, &theirs, "borrowed").await.0, 200);
    let (status, problem) = start(&u, Some(&u.bob), &theirs, json!({ "name": "Library" })).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));

    assert_eq!(give_back(&u, Some(&u.bob), &loan, json!({})).await.0, 200);
    let (status, received) = start(&u, Some(&u.bob), &theirs, json!({ "name": "Library" })).await;
    assert_eq!(status, 201, "{received}");
    let received = received["id"].as_str().unwrap();
    assert_eq!(
        give_back(&u, Some(&u.bob), received, json!({})).await.0,
        200
    );
    assert_eq!(reown(&u, &u.bob, &theirs, "owned").await.0, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn the_lender_deleting_the_loan_or_their_item_keeps_the_borrowers(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let first = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let second = add_new_to_library(&u, &u.ann, "9780306406157", "owned").await;
    let loan = lend(&u, &u.ann, &first, json!({ "borrower_id": bob })).await;
    let theirs = take(&u, &u.bob, &loan).await;
    let other = lend(&u, &u.ann, &second, json!({ "borrower_id": bob })).await;
    let others = take(&u, &u.bob, &other).await;

    assert_eq!(delete(&u, Some(&u.ann), &loan).await.0, 204);
    let path = format!("/me/library/items/{second}");
    assert_eq!(
        api(&u.app, "DELETE", &path, Some(&u.ann), None).await.0,
        204
    );

    assert_eq!(borrowed(&u, &u.bob).await, json!([]));
    for kept in [theirs, others] {
        assert_eq!(own_item(&u, &u.bob, &kept).await["ownership"], "borrowed");
        assert_eq!(reown(&u, &u.bob, &kept, "owned").await.0, 200);
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_the_borrower_uses_the_borrower_routes(pool: PgPool) {
    let u = users(pool).await;
    let (_, bob, _, cat) = three_named(&u).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let unknown = uuid::Uuid::now_v7().to_string();

    for who in [&u.ann, &cat, &u.admin] {
        let who = Some(who.as_str());
        assert_eq!(add_borrowed(&u, who, &loan).await.0, 404);
    }
    assert_eq!(add_borrowed(&u, Some(&u.bob), &unknown).await.0, 404);
    assert_eq!(add_borrowed(&u, None, &loan).await.0, 401);
    assert_eq!(loans_of(&u, &owned).await[0]["other"]["id"], bob);
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["library_item_id"],
        Value::Null
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_received_loan_is_not_reopened_beside_a_linked_open_loan(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let theirs = add_new_to_library(&u, &u.bob, "9780140328721", "borrowed").await;
    let (status, received) = start(&u, Some(&u.bob), &theirs, json!({ "name": "Library" })).await;
    assert_eq!(status, 201, "{received}");
    let received = received["id"].as_str().unwrap();
    assert_eq!(
        give_back(&u, Some(&u.bob), received, json!({})).await.0,
        200
    );

    // The same Edition, now lent to Bob by Ann, onto the item he already has.
    let edition = own_item(&u, &u.bob, &theirs).await["edition"]["id"].clone();
    let body = json!({ "edition_id": edition, "ownership": "owned" });
    let (status, owned) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{owned}");
    let loan = lend(
        &u,
        &u.ann,
        owned["id"].as_str().unwrap(),
        json!({ "borrower_id": bob }),
    )
    .await;
    assert_eq!(take(&u, &u.bob, &loan).await, theirs);

    let reopen = json!({ "returned_on": null });
    let (status, problem) = edit(&u, Some(&u.bob), received, reopen.clone()).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);
    assert_eq!(edit(&u, Some(&u.bob), received, reopen).await.0, 200);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_link_made_while_the_lender_reopens_is_kept(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    assert_eq!(give_back(&u, Some(&u.ann), &loan, json!({})).await.0, 200);

    // Hold Ann's item: her reopen has read the Loan, unlinked, and waits.
    let db = &u.app.db;
    let mut held = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM library_items WHERE id = $1::uuid FOR UPDATE")
        .bind(&owned)
        .execute(&mut *held)
        .await
        .unwrap();
    let reopen = edit(&u, Some(&u.ann), &loan, json!({ "returned_on": null }));
    let carry_on = async {
        until_blocked(db, "the reopening").await;
        let theirs = take(&u, &u.bob, &loan).await;
        held.commit().await.unwrap();
        theirs
    };
    let ((status, reopened), theirs) = tokio::join!(reopen, carry_on);
    assert_eq!(status, 200, "{reopened}");
    assert_eq!(borrowed(&u, &u.bob).await[0]["library_item_id"], theirs);
}

/// Whether nobody holds the Loan.
async fn lockable(db: &PgPool, loan: &str) -> bool {
    sqlx::query("SELECT id FROM loans WHERE id = $1::uuid FOR UPDATE NOWAIT")
        .bind(loan)
        .fetch_optional(db)
        .await
        .is_ok()
}

// Removing a User meets the other writers in the lock order, items before
// Loans, so that neither side can deadlock.

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_borrower_takes_their_items_before_the_loans(pool: PgPool) {
    let u = users(pool).await;
    set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let theirs = take(&u, &u.bob, &loan).await;

    // Bob deleting the linked item holds it, and wants the Loan next.
    let db = &u.app.db;
    let mut held = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM library_items WHERE id = $1::uuid FOR UPDATE")
        .bind(&theirs)
        .execute(&mut *held)
        .await
        .unwrap();
    let path = format!("/users/{bob}");
    let removal = api(&u.app, "DELETE", &path, Some(&u.admin), None);
    let carry_on = async {
        until_blocked(db, "the removal").await;
        let free = lockable(db, &loan).await;
        held.commit().await.unwrap();
        free
    };
    let ((status, problem), free) = tokio::join!(removal, carry_on);
    assert!(
        free,
        "the removal waits for the item while holding the Loan"
    );
    assert_eq!(status, 204, "{problem}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_takes_every_loan_of_theirs_in_id_order(pool: PgPool) {
    let u = users(pool).await;
    let ann = set_display_name(&u, &u.ann, "Ann").await;
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    // Ann and Bob lent to each other: removing both meets on these two.
    let anns = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let first = lend(&u, &u.ann, &anns, json!({ "borrower_id": bob })).await;
    let bobs = add_new_to_library(&u, &u.bob, "9780306406157", "owned").await;
    let (status, second) = start(&u, Some(&u.bob), &bobs, json!({ "borrower_id": ann })).await;
    assert_eq!(status, 201, "{second}");
    let second = second["id"].as_str().unwrap();

    let db = &u.app.db;
    let mut held = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM loans WHERE id = $1::uuid FOR UPDATE")
        .bind(&first)
        .execute(&mut *held)
        .await
        .unwrap();
    let path = format!("/users/{ann}");
    let removal = api(&u.app, "DELETE", &path, Some(&u.admin), None);
    let carry_on = async {
        until_blocked(db, "the removal").await;
        let free = lockable(db, second).await;
        held.commit().await.unwrap();
        free
    };
    let ((status, problem), free) = tokio::join!(removal, carry_on);
    assert!(free, "the later Loan is taken before the earlier one");
    assert_eq!(status, 204, "{problem}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrowed_item_is_in_one_open_loan_at_most_and_keeps_its_history(pool: PgPool) {
    let u = users(pool).await;
    let (_, bob, _, cat) = three_named(&u).await;
    let anns = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let edition = own_item(&u, &u.ann, &anns).await["edition"]["id"].clone();
    let body = json!({ "edition_id": edition, "ownership": "owned" });
    let (status, cats) = api(&u.app, "POST", "/me/library/items", Some(&cat), Some(body)).await;
    assert_eq!(status, 201, "{cats}");
    let cats = cats["id"].as_str().unwrap();
    let first = lend(&u, &u.ann, &anns, json!({ "borrower_id": bob })).await;
    let body = json!({ "borrower_id": bob });
    let (status, second) = start(&u, Some(&cat), cats, body).await;
    assert_eq!(status, 201, "{second}");
    let second = second["id"].as_str().unwrap();
    let theirs = take(&u, &u.bob, &first).await;

    let (status, problem) = add_borrowed(&u, Some(&u.bob), second).await;
    assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));

    // Ann's Loan is history once returned, so Cat's can have the item.
    assert_eq!(give_back(&u, Some(&u.ann), &first, json!({})).await.0, 200);
    assert_eq!(take(&u, &u.bob, second).await, theirs);

    // Reopening Ann's is never refused: it is the link that does not stay.
    let reopen = json!({ "returned_on": null });
    assert_eq!(edit(&u, Some(&u.ann), &first, reopen).await.0, 200);
    let links: std::collections::HashMap<String, Value> = borrowed(&u, &u.bob)
        .await
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let id = l["id"].as_str().unwrap().to_string();
            (id, l["library_item_id"].clone())
        })
        .collect();
    assert_eq!(links[&first], Value::Null);
    assert_eq!(links[second], json!(theirs));
}

async fn viewed(u: &Users, bearer: Option<&str>, library: &str, item: &str) -> (u16, Value) {
    let path = format!("/libraries/{library}/items/{item}/loans");
    api(&u.app, "GET", &path, bearer, None).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_member_reads_who_an_item_was_lent_to_and_since_when(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let bob = set_display_name(&u, &u.bob, "Bob").await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let library = library_id(&u, &u.ann).await;
    assert_eq!(
        viewed(&u, Some(&u.bob), &library, &owned).await,
        (200, json!([]))
    );
    let body = json!({ "borrower_id": bob, "started_on": "2026-01-05" });
    let first = lend(&u, &u.ann, &owned, body).await;
    return_loan(&u, &u.ann, &first).await;
    let body = json!({ "name": "Aunt Jo", "started_on": "2026-03-01" });
    let second = lend(&u, &u.ann, &owned, body).await;

    let edition = viewed(&u, Some(&u.bob), &library, &owned).await.1[0]["edition"].clone();
    let mut want = json!([
        {
            "id": second,
            "is_own": false,
            "way": "lent",
            "library_item_id": owned,
            "edition": edition,
            "other": { "kind": "name", "name": "Aunt Jo" },
            "started_on": "2026-03-01",
            "returned_on": null,
        },
        {
            "id": first,
            "is_own": false,
            "way": "lent",
            "library_item_id": owned,
            "edition": edition,
            "other": { "kind": "user", "id": bob, "display_name": "Bob" },
            "started_on": "2026-01-05",
            "returned_on": "2026-03-10",
        },
    ]);
    for viewer in [&u.bob, &u.admin] {
        assert_eq!(
            viewed(&u, Some(viewer), &library, &owned).await,
            (200, want.clone())
        );
    }
    // Its owner recorded them, and so may correct them.
    for loan in want.as_array_mut().unwrap() {
        loan["is_own"] = json!(true);
    }
    assert_eq!(
        viewed(&u, Some(&u.ann), &library, &owned).await,
        (200, want)
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_member_reads_who_a_borrowed_item_came_from(pool: PgPool) {
    let u = users(pool).await;
    let (ann, _, _, cat) = three_named(&u).await;
    let library = library_id(&u, &u.bob).await;

    // Ann records lending to Bob, who adds it as borrowed: the Loan is Ann's.
    let anns = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    let bob = user_id(&u, &u.bob).await;
    let body = json!({ "borrower_id": bob, "started_on": "2026-01-05" });
    let linked = lend(&u, &u.ann, &anns, body).await;
    let item = take(&u, &u.bob, &linked).await;
    let edition = viewed(&u, Some(&cat), &library, &item).await.1[0]["edition"].clone();
    let from_ann = json!({
        "id": linked,
        "is_own": false,
        "way": "borrowed",
        "library_item_id": item,
        "edition": edition,
        "other": { "kind": "user", "id": ann, "display_name": "Ann" },
        "started_on": "2026-01-05",
        "returned_on": null,
    });
    let (status, loans) = viewed(&u, Some(&cat), &library, &item).await;
    assert_eq!((status, &loans), (200, &json!([from_ann])));

    // Once returned, Bob may record one from outside the app too.
    return_loan(&u, &u.bob, &linked).await;
    let own = lend(&u, &u.bob, &item, json!({ "name": "City library" })).await;
    let (status, loans) = viewed(&u, Some(&cat), &library, &item).await;
    assert_eq!(status, 200, "{loans}");
    assert_eq!(loans[0]["id"], own.as_str());
    assert_eq!(loans[0]["way"], "borrowed");
    assert_eq!(
        loans[0]["other"],
        json!({ "kind": "name", "name": "City library" })
    );
    assert_eq!(loans[1]["id"], linked.as_str());
    assert_eq!(loans[1]["other"]["id"], ann.as_str());

    // The item's owner reads both: only the one from outside the app is theirs.
    let (status, loans) = viewed(&u, Some(&u.bob), &library, &item).await;
    assert_eq!(status, 200, "{loans}");
    assert_eq!(loans[0]["is_own"], true);
    assert_eq!(loans[1]["is_own"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_loan_its_borrower_entered_is_still_the_lenders(pool: PgPool) {
    let u = users(pool).await;
    let (ann, _, _, item) = bob_has_anns_book(&u).await;
    let library = library_id(&u, &u.bob).await;
    let (status, made) = record(&u, &item, &ann).await;
    assert_eq!(status, 201, "{made}");

    for (viewer, is_own) in [(&u.bob, false), (&u.ann, true)] {
        let (status, loans) = viewed(&u, Some(viewer), &library, &item).await;
        assert_eq!(status, 200, "{loans}");
        assert_eq!(loans[0]["is_own"], is_own, "{loans}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn viewed_loans_need_a_login_and_an_item_of_that_library(pool: PgPool) {
    let u = users(pool).await;
    let owned = add_new_to_library(&u, &u.ann, "9780140328721", "owned").await;
    lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
    let library = library_id(&u, &u.ann).await;
    let bobs = library_id(&u, &u.bob).await;
    let unknown = uuid::Uuid::now_v7().to_string();

    assert_eq!(viewed(&u, None, &library, &owned).await.0, 401);
    for (library, item) in [(&bobs, &owned), (&unknown, &owned), (&library, &unknown)] {
        let (status, problem) = viewed(&u, Some(&u.bob), library, item).await;
        assert_eq!(status, 404, "{problem}");
    }
}

/// Ann owns one book and Bob has it in hand: the ids of both, and of Ann's item
/// and Bob's borrowed one.
async fn bob_has_anns_book(u: &Users) -> (String, String, String, String) {
    let ann = set_display_name(u, &u.ann, "Ann").await;
    let bob = set_display_name(u, &u.bob, "Bob").await;
    let owned = add_new_to_library(u, &u.ann, "9780140328721", "owned").await;
    let theirs = borrow_same(u, &u.bob, &u.ann, &owned).await;
    (ann, bob, owned, theirs)
}

/// Add the Edition of another's item as borrowed, and say the new item's id.
async fn borrow_same(u: &Users, bearer: &str, owner: &str, item: &str) -> String {
    let edition = own_item(u, owner, item).await["edition"]["id"].clone();
    let body = json!({ "edition_id": edition, "ownership": "borrowed" });
    let (status, added) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(bearer),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{added}");
    added["id"].as_str().unwrap().to_string()
}

/// Bob records that `lender` lent him the book of his item.
async fn record(u: &Users, item: &str, lender: &str) -> (u16, Value) {
    start(u, Some(&u.bob), item, json!({ "lender_id": lender })).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrower_records_who_lent_it_and_both_sides_see_it(pool: PgPool) {
    let u = users(pool).await;
    let (ann, bob, owned, theirs) = bob_has_anns_book(&u).await;

    let body = json!({ "lender_id": ann, "started_on": "2026-01-05" });
    let (status, loan) = start(&u, Some(&u.bob), &theirs, body).await;
    assert_eq!(status, 201, "{loan}");
    assert_eq!(
        loan,
        json!({
            "id": loan["id"],
            "way": "borrowed",
            "is_own": false,
            "library_item_id": theirs,
            "edition": loan["edition"],
            "other": { "kind": "user", "id": ann, "display_name": "Ann" },
            "started_on": "2026-01-05",
            "returned_on": null,
        })
    );
    assert_eq!(borrowed(&u, &u.bob).await, json!([loan]));
    let anns = own_loans(&u, &u.ann).await;
    assert_eq!(anns[0]["id"], loan["id"]);
    assert_eq!(anns[0]["way"], "lent");
    assert_eq!(anns[0]["library_item_id"], owned.as_str());
    assert_eq!(
        anns[0]["other"],
        json!({ "kind": "user", "id": bob, "display_name": "Bob" })
    );
    assert_eq!(own_item(&u, &u.ann, &owned).await["lent"], true);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_lender_who_cannot_have_lent_it_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let (ann, bob, owned, theirs) = bob_has_anns_book(&u).await;
    let (_, me) = api(&u.app, "GET", "/me", Some(&u.admin), None).await;
    let nameless = me["id"].as_str().unwrap().to_string();
    for lender in [bob.clone(), uuid::Uuid::now_v7().to_string(), nameless] {
        let (status, problem) = record(&u, &theirs, &lender).await;
        assert_eq!(status, 422, "{lender} {problem}");
    }
    for body in [
        json!({ "lender_id": ann, "name": "Jo" }),
        json!({ "lender_id": ann, "borrower_id": ann }),
    ] {
        let (status, problem) = start(&u, Some(&u.bob), &theirs, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }
    // A borrower with no display name has nothing to show the lender.
    let anns = borrow_same(&u, &u.admin, &u.ann, &owned).await;
    let body = json!({ "lender_id": ann });
    let (status, problem) = start(&u, Some(&u.admin), &anns, body).await;
    assert_eq!(status, 422, "{problem}");
    // Only a borrowed book has a lender.
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let cat_id = set_display_name(&u, &cat, "Cat").await;
    let mine = add_new_to_library(&u, &u.bob, "9780306406157", "owned").await;
    assert_eq!(record(&u, &mine, &ann).await.0, 422);
    let wished = add_new_to_library(&u, &u.bob, "9780131103627", "wishlist").await;
    let (status, problem) = record(&u, &wished, &ann).await;
    assert_eq!(
        (status, &problem["code"]),
        (409, &json!("loan_needs_ownership"))
    );

    // Cat has no copy, then only wishes for one, then only borrows one.
    let refused = || async {
        let (status, problem) = record(&u, &theirs, &cat_id).await;
        assert_eq!(
            (status, &problem["code"]),
            (409, &json!("lender_not_owner")),
            "{problem}"
        );
    };
    refused().await;
    let cats = borrow_same(&u, &cat, &u.ann, &owned).await;
    refused().await;
    let path = format!("/me/library/items/{cats}");
    let body = json!({ "ownership": "wishlist" });
    assert_eq!(
        api(&u.app, "PATCH", &path, Some(&cat), Some(body)).await.0,
        200
    );
    refused().await;
    assert_eq!(borrowed(&u, &u.bob).await, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_second_record_of_an_open_loan_is_refused(pool: PgPool) {
    let u = users(pool).await;
    let (ann, _, owned, theirs) = bob_has_anns_book(&u).await;
    let taken = |(status, problem): (u16, Value)| {
        assert_eq!((status, &problem["code"]), (409, &json!("loan_open")));
    };
    // Ann typed his name instead of picking him.
    let typed = lend(&u, &u.ann, &owned, json!({ "name": "Bob" })).await;
    taken(record(&u, &theirs, &ann).await);
    assert_eq!(give_back(&u, Some(&u.ann), &typed, json!({})).await.0, 200);
    // Bob typed where it came from.
    let (status, jo) = start(&u, Some(&u.bob), &theirs, json!({ "name": "Jo" })).await;
    assert_eq!(status, 201, "{jo}");
    taken(record(&u, &theirs, &ann).await);
    assert_eq!(
        delete(&u, Some(&u.bob), jo["id"].as_str().unwrap()).await.0,
        204
    );

    assert_eq!(record(&u, &theirs, &ann).await.0, 201);
    taken(record(&u, &theirs, &ann).await);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn one_of_two_borrowers_racing_for_a_copy_gets_it(pool: PgPool) {
    let u = users(pool).await;
    let (ann, _, owned, theirs) = bob_has_anns_book(&u).await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    set_display_name(&u, &cat, "Cat").await;
    let cats = borrow_same(&u, &cat, &u.ann, &owned).await;

    // Hold Ann's item until both have found it free and wait for it.
    let db = &u.app.db;
    let mut held = db.begin().await.unwrap();
    sqlx::query("SELECT id FROM library_items WHERE id = $1::uuid FOR UPDATE")
        .bind(&owned)
        .execute(&mut *held)
        .await
        .unwrap();
    let release = async {
        until_blocked(db, "a borrower").await;
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        held.commit().await.unwrap();
    };
    let body = json!({ "lender_id": ann });
    let (bobs, cats, ()) = tokio::join!(
        start(&u, Some(&u.bob), &theirs, body.clone()),
        start(&u, Some(&cat), &cats, body.clone()),
        release
    );
    let mut statuses = [bobs.0, cats.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [201, 409], "{} {}", bobs.1, cats.1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn either_side_corrects_reopens_and_deletes(pool: PgPool) {
    let u = users(pool).await;
    u.app.clock.set(datetime!(2026-03-10 12:00 UTC));
    let (ann, _, owned, theirs) = bob_has_anns_book(&u).await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let (_, loan) = record(&u, &theirs, &ann).await;
    let loan = loan["id"].as_str().unwrap();
    let bearer = Some(u.bob.as_str());

    for who in [&cat, &u.admin] {
        let who = Some(who.as_str());
        assert_eq!(edit(&u, who, loan, json!({})).await.0, 404);
        assert_eq!(delete(&u, who, loan).await.0, 404);
    }
    let body = json!({ "started_on": "2026-02-01", "returned_on": "2026-03-01" });
    let (status, changed) = edit(&u, bearer, loan, body).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(borrowed(&u, &u.bob).await, json!([changed]));
    assert_eq!(own_loans(&u, &u.ann).await[0]["returned_on"], "2026-03-01");
    let (status, reopened) = edit(&u, bearer, loan, json!({ "returned_on": null })).await;
    assert_eq!(status, 200, "{reopened}");
    assert_eq!(reopened["returned_on"], Value::Null);
    assert_eq!(reopened["library_item_id"], theirs.as_str());

    // Who it is with is the lender's to change.
    for body in [json!({ "name": "Jo" }), json!({ "borrower_id": ann })] {
        let (status, problem) = edit(&u, bearer, loan, body.clone()).await;
        assert_eq!(status, 422, "{body} {problem}");
    }

    assert_eq!(delete(&u, bearer, loan).await.0, 204);
    assert_eq!(own_loans(&u, &u.ann).await, json!([]));
    assert_eq!(own_item(&u, &u.ann, &owned).await["lent"], false);
    assert_eq!(own_item(&u, &u.bob, &theirs).await["ownership"], "borrowed");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrower_is_refused_a_reopen_that_no_longer_holds(pool: PgPool) {
    let u = users(pool).await;
    let (ann, _, owned, theirs) = bob_has_anns_book(&u).await;
    let (_, loan) = record(&u, &theirs, &ann).await;
    let loan = loan["id"].as_str().unwrap();
    let bearer = Some(u.bob.as_str());
    assert_eq!(give_back(&u, bearer, loan, json!({})).await.0, 200);
    let refused = |code: &'static str| {
        let u = &u;
        async move {
            let reopen = json!({ "returned_on": null });
            let (status, problem) = edit(u, Some(&u.bob), loan, reopen).await;
            assert_eq!((status, &problem["code"]), (409, &json!(code)), "{problem}");
        }
    };

    let (status, jo) = start(&u, bearer, &theirs, json!({ "name": "Jo" })).await;
    assert_eq!(status, 201, "{jo}");
    refused("loan_open").await;
    assert_eq!(delete(&u, bearer, jo["id"].as_str().unwrap()).await.0, 204);

    assert_eq!(reown(&u, &u.bob, &theirs, "owned").await.0, 200);
    refused("loan_needs_ownership").await;
    assert_eq!(reown(&u, &u.bob, &theirs, "borrowed").await.0, 200);

    let other = lend(&u, &u.ann, &owned, json!({ "name": "Jo" })).await;
    refused("loan_open").await;
    assert_eq!(delete(&u, Some(&u.ann), &other).await.0, 204);
    assert_eq!(reown(&u, &u.ann, &owned, "borrowed").await.0, 200);
    refused("loan_needs_ownership").await;
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["library_item_id"],
        theirs.as_str()
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_side_manages_a_loan_the_other_recorded(pool: PgPool) {
    let u = users(pool).await;
    let (ann, bob, owned, theirs) = bob_has_anns_book(&u).await;
    let reopen = json!({ "returned_on": null });
    let dated = json!({ "started_on": "2020-01-01" });

    // Bob records it, Ann manages it.
    let (_, loan) = record(&u, &theirs, &ann).await;
    let loan = loan["id"].as_str().unwrap();
    let lender = Some(u.ann.as_str());
    assert_eq!(edit(&u, lender, loan, dated.clone()).await.0, 200);
    assert_eq!(give_back(&u, lender, loan, json!({})).await.0, 200);
    let (status, reopened) = edit(&u, lender, loan, reopen.clone()).await;
    assert_eq!(status, 200, "{reopened}");
    assert_eq!(
        borrowed(&u, &u.bob).await[0]["library_item_id"],
        theirs.as_str()
    );
    assert_eq!(delete(&u, lender, loan).await.0, 204);
    assert_eq!(borrowed(&u, &u.bob).await, json!([]));

    // Ann records it, Bob manages it.
    let loan = lend(&u, &u.ann, &owned, json!({ "borrower_id": bob })).await;
    let borrower = Some(u.bob.as_str());
    let (status, changed) = edit(&u, borrower, &loan, dated).await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["started_on"], "2020-01-01");
    assert_eq!(give_back(&u, borrower, &loan, json!({})).await.0, 200);
    assert_eq!(edit(&u, borrower, &loan, reopen).await.0, 200);
    assert_eq!(delete(&u, borrower, &loan).await.0, 204);
    assert_eq!(own_loans(&u, &u.ann).await, json!([]));
}

/// Whoever writes, as the previous release does with plain SQL.
#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_is_in_one_open_loan_whichever_side_it_is_on(pool: PgPool) {
    let u = users(pool.clone()).await;
    // Ann owns two books; Bob has borrowed one.
    for (email, ownership) in [
        ("ann@example.com", "owned"),
        ("ann@example.com", "owned"),
        ("bob@example.com", "borrowed"),
    ] {
        sqlx::query(
            "WITH e AS (
                 INSERT INTO editions (id, title, format, source, created_at)
                 VALUES (gen_random_uuid(), 'Book', 'physical', 'manual', now())
                 RETURNING id
             )
             INSERT INTO library_items
                 (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
             SELECT gen_random_uuid(), l.id, l.user_id, e.id, $2, clock_timestamp(), now()
             FROM libraries l JOIN users w ON w.id = l.user_id, e
             WHERE w.email = $1",
        )
        .bind(email)
        .bind(ownership)
        .execute(&pool)
        .await
        .unwrap();
    }
    drop(u);
    let lend = async |which: i64| {
        sqlx::query(
            "INSERT INTO loans (id, library_item_id, user_id, direction, borrower_id,
                                borrower_item_id, created_at, updated_at)
             SELECT gen_random_uuid(), mine.id, mine.user_id, 'lent', theirs.user_id,
                    theirs.id, now(), now()
             FROM (SELECT * FROM library_items WHERE ownership = 'owned'
                   ORDER BY created_at OFFSET $1 LIMIT 1) mine,
                  library_items theirs
             WHERE theirs.ownership = 'borrowed'",
        )
        .bind(which)
        .execute(&pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(|e| {
            e.as_database_error()
                .and_then(|e| e.constraint())
                .map(str::to_string)
        })
    };

    assert_eq!(lend(0).await, Ok(1));
    assert_eq!(lend(1).await, Err(Some("loan_sides_one_open".to_string())));

    sqlx::query("UPDATE loans SET returned_on = current_date")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(lend(1).await, Ok(1));
}
