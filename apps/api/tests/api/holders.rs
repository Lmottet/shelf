//! "Who owns this?": the caller's own item for an Edition, and the other Users
//! who own it.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn holders(u: &Users, bearer: Option<&str>, edition: Uuid) -> (u16, Value) {
    let path = format!("/editions/{edition}/holders");
    api(&u.app, "GET", &path, bearer, None).await
}

async fn answer(u: &Users, bearer: &str, edition: Uuid) -> Value {
    let (status, body) = holders(u, Some(bearer), edition).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn add(u: &Users, bearer: &str, edition: Uuid, ownership: &str) -> String {
    let body = json!({ "edition_id": edition, "ownership": ownership });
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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn mine_is_your_item_whatever_its_ownership(pool: PgPool) {
    let u = users(pool).await;
    for (isbn, ownership) in [
        ("9780140328721", "owned"),
        ("9780306406157", "borrowed"),
        ("9780131103627", "wishlist"),
    ] {
        let edition = shared_edition(&u.pool, isbn, "A Book").await;
        let item = add(&u, &u.ann, edition, ownership).await;
        assert_eq!(
            answer(&u, &u.ann, edition).await,
            json!({
                "mine": { "item_id": item, "ownership": ownership, "lent": false },
                "owners": [],
                "same_tome": [],
            })
        );
        // Bob's Library holds nothing of it, and Ann's is private.
        assert_eq!(
            answer(&u, &u.bob, edition).await,
            json!({ "mine": null, "owners": [], "same_tome": [] })
        );
    }
}

async fn say(u: &Users, method: &str, path: &str, bearer: &str, body: Value) -> Value {
    let (status, answer) = api(&u.app, method, path, Some(bearer), Some(body)).await;
    assert!(status < 300, "{path} {status} {answer}");
    answer
}

async fn my_id(u: &Users, bearer: &str) -> String {
    let (_, me) = api(&u.app, "GET", "/me", Some(bearer), None).await;
    me["id"].as_str().unwrap().to_string()
}

async fn library_id(u: &Users, bearer: &str) -> String {
    let (_, library) = api(&u.app, "GET", "/me/library", Some(bearer), None).await;
    library["id"].as_str().unwrap().to_string()
}

async fn show(u: &Users, bearer: &str, visibility: &str) {
    let body = json!({ "visibility": visibility });
    say(u, "PATCH", "/me/library", bearer, body).await;
}

async fn name(u: &Users, bearer: &str, display_name: &str) {
    let body = json!({ "display_name": display_name });
    say(u, "PATCH", "/me", bearer, body).await;
}

async fn lend(u: &Users, bearer: &str, item: &str, to: Value) -> String {
    let path = format!("/me/library/items/{item}/loans");
    let loan = say(u, "POST", &path, bearer, to).await;
    loan["id"].as_str().unwrap().to_string()
}

async fn give_back(u: &Users, bearer: &str, loan: &str) {
    let path = format!("/me/loans/{loan}/return");
    say(u, "POST", &path, bearer, json!({})).await;
}

fn owner_items(answer: &Value) -> Vec<&str> {
    let owners = answer["owners"].as_array().unwrap();
    owners
        .iter()
        .map(|o| o["item_id"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_owner_is_listed_with_their_library_and_nothing_else_of_their_item(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    name(&u, &u.ann, "Ann").await;
    show(&u, &u.ann, "visible").await;
    let item = add(&u, &u.ann, edition, "owned").await;
    let path = format!("/me/library/items/{item}");
    let private = json!({ "rating": 5, "notes": "for my eyes only" });
    say(&u, "PATCH", &path, &u.ann, private).await;
    let body = json!({ "name": "Angst", "is_spoiler": true, "color": "#aa00ff" });
    let tag = say(&u, "POST", "/tags", &u.admin, body).await;
    let tagged = format!("{path}/tags/{}", tag["id"].as_str().unwrap());
    say(&u, "PUT", &tagged, &u.ann, json!({})).await;
    say(
        &u,
        "POST",
        &format!("{path}/readings"),
        &u.ann,
        json!({ "started_on": "2026-01-05" }),
    )
    .await;
    lend(&u, &u.ann, &item, json!({ "name": "Aunt Jo" })).await;

    // Bob's own Library is private, and he still sees that Ann owns it.
    assert_eq!(
        answer(&u, &u.bob, edition).await,
        json!({
            "mine": null,
            "owners": [{
                "user": { "id": my_id(&u, &u.ann).await, "display_name": "Ann" },
                "library_id": library_id(&u, &u.ann).await,
                "item_id": item,
                "lent": true,
            }],
            "same_tome": [],
        })
    );
    // Your own item in a visible Library is `mine` only.
    let own = answer(&u, &u.ann, edition).await;
    assert_eq!(own["mine"]["item_id"], item.as_str());
    assert_eq!(own["owners"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn private_libraries_borrowed_items_and_wishlists_are_never_owners(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    add(&u, &u.ann, edition, "owned").await;
    assert_eq!(answer(&u, &u.bob, edition).await["owners"], json!([]));
    // An Admin sees no more than anyone.
    assert_eq!(answer(&u, &u.admin, edition).await["owners"], json!([]));

    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    for (who, ownership) in [(&u.bob, "borrowed"), (&cat, "wishlist")] {
        show(&u, who, "visible").await;
        add(&u, who, edition, ownership).await;
    }
    assert_eq!(answer(&u, &u.admin, edition).await["owners"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_is_lent_while_its_loan_is_open(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    show(&u, &u.ann, "visible").await;
    name(&u, &u.bob, "Bob").await;
    let item = add(&u, &u.ann, edition, "owned").await;
    let bob = my_id(&u, &u.bob).await;

    for to in [json!({ "name": "Aunt Jo" }), json!({ "borrower_id": bob })] {
        let loan = lend(&u, &u.ann, &item, to).await;
        assert_eq!(answer(&u, &u.ann, edition).await["mine"]["lent"], true);
        let seen = answer(&u, &u.admin, edition).await;
        assert_eq!(owner_items(&seen), [item.as_str()]);
        assert_eq!(seen["owners"][0]["lent"], true);
        give_back(&u, &u.ann, &loan).await;
        assert_eq!(answer(&u, &u.ann, edition).await["mine"]["lent"], false);
        assert_eq!(
            answer(&u, &u.admin, edition).await["owners"][0]["lent"],
            false
        );
    }

    // A Loan received on a borrowed item does not make it lent.
    let other = shared_edition(&u.pool, "9780306406157", "Another").await;
    let borrowed = add(&u, &u.ann, other, "borrowed").await;
    lend(&u, &u.ann, &borrowed, json!({ "name": "Aunt Jo" })).await;
    assert_eq!(answer(&u, &u.ann, other).await["mine"]["lent"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn owners_are_sorted_by_display_name_and_the_nameless_come_last(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let dan = bearer_for(&u.app, "sub-dan", "dan@example.com", "member").await;
    let eve = bearer_for(&u.app, "sub-eve", "eve@example.com", "member").await;
    // The nameless add theirs first, the higher user id before the lower, so
    // neither age nor item order gives the expected answer.
    let mut nameless = [
        (my_id(&u, &u.admin).await, &u.admin),
        (my_id(&u, &eve).await, &eve),
    ];
    nameless.sort_by(|a, b| b.0.cmp(&a.0));
    let mut items = Vec::new();
    for (who, display_name) in [
        (nameless[0].1, None),
        (nameless[1].1, None),
        (&u.bob, Some("Zoe")),
        (&u.ann, Some("bea")),
        (&cat, Some("Abe")),
    ] {
        if let Some(display_name) = display_name {
            name(&u, who, display_name).await;
        }
        show(&u, who, "visible").await;
        items.push(add(&u, who, edition, "owned").await);
    }

    let seen = answer(&u, &dan, edition).await;
    assert_eq!(
        owner_items(&seen),
        [&items[4], &items[3], &items[2], &items[1], &items[0]]
    );
    assert_eq!(seen["owners"][3]["user"]["display_name"], Value::Null);
    assert_eq!(seen["owners"][4]["user"]["display_name"], Value::Null);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn holders_need_a_login_and_hide_other_users_manual_editions(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({ "title": "Mine alone", "format": "ebook" });
    let manual = say(&u, "POST", "/editions", &u.ann, body).await;
    let manual: Uuid = manual["id"].as_str().unwrap().parse().unwrap();

    assert_eq!(holders(&u, None, manual).await.0, 401);
    assert_eq!(holders(&u, Some(&u.bob), manual).await.0, 404);
    assert_eq!(holders(&u, Some(&u.admin), manual).await.0, 404);
    assert_eq!(holders(&u, Some(&u.ann), Uuid::now_v7()).await.0, 404);

    show(&u, &u.ann, "visible").await;
    assert_eq!(
        answer(&u, &u.ann, manual).await,
        json!({ "mine": null, "owners": [], "same_tome": [] })
    );
    let item = add(&u, &u.ann, manual, "owned").await;
    assert_eq!(
        answer(&u, &u.ann, manual).await,
        json!({
            "mine": { "item_id": item, "ownership": "owned", "lent": false },
            "owners": [],
            "same_tome": [],
        })
    );
}

async fn series(u: &Users, name: &str) -> String {
    let series = say(u, "POST", "/series", &u.ann, json!({ "name": name })).await;
    series["id"].as_str().unwrap().to_string()
}

async fn put(u: &Users, bearer: &str, edition: Uuid, series: &str, place: Value) {
    let path = format!("/editions/{edition}/series/{series}");
    say(u, "PUT", &path, bearer, place).await;
}

/// A shared Edition with a year, put at `position` in `series`.
async fn tome(
    u: &Users,
    series: &str,
    isbn13: &str,
    title: &str,
    year: Option<i32>,
    position: f64,
) -> Uuid {
    let id = shared_edition(&u.pool, isbn13, title).await;
    let path = format!("/editions/{id}");
    say(
        u,
        "PATCH",
        &path,
        &u.admin,
        json!({ "publication_year": year }),
    )
    .await;
    put(u, &u.ann, id, series, json!({ "position": position })).await;
    id
}

async fn manual_tome(u: &Users, bearer: &str, series: &str, position: f64) -> Uuid {
    let body = json!({ "title": "My scan", "format": "ebook" });
    let manual = say(u, "POST", "/editions", bearer, body).await;
    let id: Uuid = manual["id"].as_str().unwrap().parse().unwrap();
    put(u, bearer, id, series, json!({ "position": position })).await;
    id
}

fn same_tome(answer: &Value) -> Vec<Uuid> {
    let entries = answer["same_tome"].as_array().unwrap();
    entries
        .iter()
        .map(|e| e["edition"]["id"].as_str().unwrap().parse().unwrap())
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn same_tome_is_the_same_series_at_exactly_the_same_position(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let other = series(&u, "Another saga").await;
    let french = tome(&u, &saga, "9780140328721", "Le tome", Some(2001), 4.0).await;
    let english = tome(&u, &saga, "9780306406157", "The tome", Some(1990), 4.0).await;
    let path = format!("/editions/{english}");
    say(&u, "PATCH", &path, &u.admin, json!({ "language": "eng" })).await;
    let split = tome(&u, &saga, "9780131103627", "Tome, part 1", None, 4.1).await;
    tome(&u, &other, "9780201633610", "Elsewhere", None, 4.0).await;

    let seen = answer(&u, &u.bob, french).await;
    assert_eq!(same_tome(&seen), [english]);
    let entry = &seen["same_tome"][0];
    assert_eq!(entry["edition"]["language"], "eng");
    assert_eq!(entry["edition"]["series"][0]["position"], 4.0);
    assert_eq!(entry["mine"], Value::Null);
    assert_eq!(entry["owners"], json!([]));
    assert_eq!(same_tome(&answer(&u, &u.bob, split).await), [] as [Uuid; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn labels_and_unpositioned_memberships_match_nothing(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let labelled = shared_edition(&u.pool, "9780140328721", "One").await;
    let twin = shared_edition(&u.pool, "9780306406157", "Two").await;
    let bare = shared_edition(&u.pool, "9780131103627", "Three").await;
    let alone = shared_edition(&u.pool, "9780201633610", "In no Series").await;
    for edition in [labelled, twin] {
        put(&u, &u.ann, edition, &saga, json!({ "label": "HS" })).await;
    }
    put(&u, &u.ann, bare, &saga, json!({})).await;

    for edition in [labelled, bare, alone] {
        assert_eq!(answer(&u, &u.bob, edition).await["same_tome"], json!([]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_matched_through_two_series_is_listed_once(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let universe = series(&u, "Universe").await;
    let asked = tome(&u, &saga, "9780140328721", "Asked", None, 2.0).await;
    let both = tome(&u, &saga, "9780306406157", "Both", Some(2000), 2.0).await;
    let one = tome(&u, &universe, "9780131103627", "One", Some(2001), 9.0).await;
    for edition in [asked, both] {
        put(&u, &u.ann, edition, &universe, json!({ "position": 9 })).await;
    }

    assert_eq!(same_tome(&answer(&u, &u.bob, asked).await), [both, one]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn same_tome_is_ordered_by_year_then_title_then_id(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let asked = tome(&u, &saga, "9780140328721", "Asked", None, 1.0).await;
    let unknown = tome(&u, &saga, "9780306406157", "Aaa", None, 1.0).await;
    let late = tome(&u, &saga, "9780131103627", "Aaa", Some(2010), 1.0).await;
    let zebra = tome(&u, &saga, "9780201633610", "Zebra", Some(2000), 1.0).await;
    let first = tome(&u, &saga, "9780596007126", "apple", Some(2000), 1.0).await;
    let second = tome(&u, &saga, "9781491950357", "apple", Some(2000), 1.0).await;

    assert_eq!(
        same_tome(&answer(&u, &u.bob, asked).await),
        [first, second, zebra, late, unknown]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn each_same_tome_edition_has_its_own_mine_and_owners(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let asked = tome(&u, &saga, "9780140328721", "Asked", None, 1.0).await;
    let lent = tome(&u, &saga, "9780306406157", "Lent", Some(2000), 1.0).await;
    let held = tome(&u, &saga, "9780131103627", "Held", Some(2001), 1.0).await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let dan = bearer_for(&u.app, "sub-dan", "dan@example.com", "member").await;
    for who in [&u.ann, &u.bob, &cat, &dan] {
        show(&u, who, "visible").await;
    }
    let anns = add(&u, &u.ann, lent, "owned").await;
    lend(&u, &u.ann, &anns, json!({ "name": "Aunt Jo" })).await;
    let cats = add(&u, &cat, held, "owned").await;
    add(&u, &dan, held, "borrowed").await;
    add(&u, &dan, lent, "wishlist").await;
    // The Admin's Library is private.
    add(&u, &u.admin, held, "owned").await;
    let bobs = add(&u, &u.bob, held, "owned").await;

    let seen = answer(&u, &u.bob, asked).await;
    assert_eq!(same_tome(&seen), [lent, held]);
    assert_eq!(seen["owners"], json!([]));
    let [first, second] = [&seen["same_tome"][0], &seen["same_tome"][1]];
    assert_eq!(first["mine"], Value::Null);
    assert_eq!(owner_items(first), [anns.as_str()]);
    assert_eq!(first["owners"][0]["lent"], true);
    assert_eq!(
        second["mine"],
        json!({ "item_id": bobs, "ownership": "owned", "lent": false })
    );
    // Bob owns it in a visible Library, and is still not among its owners.
    assert_eq!(owner_items(second), [cats.as_str()]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn same_tome_has_your_manual_editions_and_nobody_elses(pool: PgPool) {
    let u = users(pool).await;
    let saga = series(&u, "Saga").await;
    let shared = tome(&u, &saga, "9780140328721", "Shared", None, 1.0).await;
    show(&u, &u.ann, "visible").await;
    let manual = manual_tome(&u, &u.ann, &saga, 1.0).await;
    add(&u, &u.ann, manual, "owned").await;

    assert_eq!(same_tome(&answer(&u, &u.ann, shared).await), [manual]);
    for other in [&u.bob, &u.admin] {
        assert_eq!(answer(&u, other, shared).await["same_tome"], json!([]));
    }
    // Asked about, a manual Edition has no same tome.
    assert_eq!(answer(&u, &u.ann, manual).await["same_tome"], json!([]));
}
