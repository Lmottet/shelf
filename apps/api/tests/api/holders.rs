//! "Who owns this?": the caller's own item for an Edition, the other Users who
//! own it, and those who have it as borrowed or on their Wishlist.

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

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn mine_is_your_item_whatever_its_ownership(pool: PgPool) {
    let u = users(pool).await;
    for (isbn, ownership) in [
        ("9780140328721", "owned"),
        ("9780306406157", "borrowed"),
        ("9780131103627", "wishlist"),
    ] {
        let edition = shared_edition(&u.pool, isbn, "A Book").await;
        let item = add_to_library(&u, &u.ann, edition, ownership).await;
        assert_eq!(
            answer(&u, &u.ann, edition).await,
            json!({
                "mine": { "item_id": item, "ownership": ownership, "lent": false },
                "owners": [],
                "others": [],
                "same_tome": [],
            })
        );
        // Bob has none of his own, and sees her among the owners only if she owns
        // it, among the others if not.
        let seen = answer(&u, &u.bob, edition).await;
        assert_eq!(seen["mine"], Value::Null);
        let owners: Vec<&str> = if ownership == "owned" {
            vec![&item]
        } else {
            vec![]
        };
        assert_eq!(owner_items(&seen), owners);
        let others: Vec<(&str, &str)> = if ownership == "owned" {
            vec![]
        } else {
            vec![(&item, ownership)]
        };
        assert_eq!(other_items(&seen), others);
    }
}

async fn say(u: &Users, method: &str, path: &str, bearer: &str, body: Value) -> Value {
    let (status, answer) = api(&u.app, method, path, Some(bearer), Some(body)).await;
    assert!(status < 300, "{path} {status} {answer}");
    answer
}

fn owner_items(answer: &Value) -> Vec<&str> {
    let owners = answer["owners"].as_array().unwrap();
    owners
        .iter()
        .map(|o| o["item_id"].as_str().unwrap())
        .collect()
}

fn other_items(answer: &Value) -> Vec<(&str, &str)> {
    let others = answer["others"].as_array().unwrap();
    others
        .iter()
        .map(|o| {
            (
                o["item_id"].as_str().unwrap(),
                o["ownership"].as_str().unwrap(),
            )
        })
        .collect()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_owner_is_listed_with_their_library_and_nothing_else_of_their_item(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    set_display_name(&u, &u.ann, "Ann").await;
    let item = add_to_library(&u, &u.ann, edition, "owned").await;
    let path = format!("/me/library/items/{item}");
    let private = json!({ "rating": 5, "notes": "for my eyes only" });
    say(&u, "PATCH", &path, &u.ann, private).await;
    let tag = create_tag(&u, "Angst", true, false).await;
    let tagged = format!("{path}/tags/{tag}");
    say(&u, "PUT", &tagged, &u.ann, json!({})).await;
    create_reading(&u, &u.ann, &item, json!({ "started_on": "2026-01-05" })).await;
    lend(&u, &u.ann, &item, json!({ "name": "Aunt Jo" })).await;

    assert_eq!(
        answer(&u, &u.bob, edition).await,
        json!({
            "mine": null,
            "owners": [{
                "user": { "id": user_id(&u, &u.ann).await, "display_name": "Ann" },
                "library_id": library_id(&u, &u.ann).await,
                "item_id": item,
                "lent": true,
            }],
            "others": [],
            "same_tome": [],
        })
    );
    // Your own item is `mine` only.
    let own = answer(&u, &u.ann, edition).await;
    assert_eq!(own["mine"]["item_id"], item.as_str());
    assert_eq!(own["owners"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn borrowed_items_and_wishlists_are_listed_apart_from_the_owners(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    set_display_name(&u, &u.bob, "Bob").await;
    let item = add_to_library(&u, &u.bob, edition, "borrowed").await;
    // Given back: still an item held as borrowed.
    let loan = lend(&u, &u.bob, &item, json!({ "name": "Aunt Jo" })).await;
    return_loan(&u, &u.bob, &loan).await;

    let seen = answer(&u, &u.ann, edition).await;
    assert_eq!(seen["owners"], json!([]));
    assert_eq!(
        seen["others"],
        json!([{
            "user": { "id": user_id(&u, &u.bob).await, "display_name": "Bob" },
            "library_id": library_id(&u, &u.bob).await,
            "item_id": item,
            "ownership": "borrowed",
        }])
    );
    // Your own item is `mine` only.
    assert_eq!(answer(&u, &u.bob, edition).await["others"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn others_are_sorted_by_display_name_whatever_their_ownership(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let dan = bearer_for(&u.app, "sub-dan", "dan@example.com", "member").await;
    let nameless = add_to_library(&u, &u.admin, edition, "borrowed").await;
    let mut items = Vec::new();
    for (who, display_name, ownership) in [
        (&u.ann, "Zoe", "borrowed"),
        (&u.bob, "bea", "wishlist"),
        (&cat, "Abe", "borrowed"),
    ] {
        set_display_name(&u, who, display_name).await;
        items.push(add_to_library(&u, who, edition, ownership).await);
    }

    assert_eq!(
        other_items(&answer(&u, &dan, edition).await),
        [
            (items[2].as_str(), "borrowed"),
            (items[1].as_str(), "wishlist"),
            (items[0].as_str(), "borrowed"),
            (nameless.as_str(), "borrowed"),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_item_is_lent_while_its_loan_is_open(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    set_display_name(&u, &u.bob, "Bob").await;
    let item = add_to_library(&u, &u.ann, edition, "owned").await;
    let bob = user_id(&u, &u.bob).await;

    for to in [json!({ "name": "Aunt Jo" }), json!({ "borrower_id": bob })] {
        let loan = lend(&u, &u.ann, &item, to).await;
        assert_eq!(answer(&u, &u.ann, edition).await["mine"]["lent"], true);
        let seen = answer(&u, &u.admin, edition).await;
        assert_eq!(owner_items(&seen), [item.as_str()]);
        assert_eq!(seen["owners"][0]["lent"], true);
        return_loan(&u, &u.ann, &loan).await;
        assert_eq!(answer(&u, &u.ann, edition).await["mine"]["lent"], false);
        assert_eq!(
            answer(&u, &u.admin, edition).await["owners"][0]["lent"],
            false
        );
    }

    // A Loan received on a borrowed item does not make it lent.
    let other = shared_edition(&u.pool, "9780306406157", "Another").await;
    let borrowed = add_to_library(&u, &u.ann, other, "borrowed").await;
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
        (user_id(&u, &u.admin).await, &u.admin),
        (user_id(&u, &eve).await, &eve),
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
            set_display_name(&u, who, display_name).await;
        }
        items.push(add_to_library(&u, who, edition, "owned").await);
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
async fn holders_need_a_login_and_treat_a_manual_edition_like_any_other(pool: PgPool) {
    let u = users(pool).await;
    let body = json!({ "title": "Home made", "format": "ebook" });
    let manual = create_manual_edition(&u, &u.ann, body).await;
    let manual: Uuid = manual["id"].as_str().unwrap().parse().unwrap();

    assert_eq!(holders(&u, None, manual).await.0, 401);
    assert_eq!(holders(&u, Some(&u.bob), Uuid::now_v7()).await.0, 404);
    let item = add_to_library(&u, &u.ann, manual, "owned").await;
    let seen = answer(&u, &u.bob, manual).await;
    assert_eq!(owner_items(&seen), [item.as_str()]);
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
    correct_edition(u, id, json!({ "publication_year": year })).await;
    put_in_series(u, &u.ann, id, series, json!({ "position": position })).await;
    id
}

async fn manual_tome(u: &Users, bearer: &str, series: &str, position: f64) -> Uuid {
    let body = json!({ "title": "My scan", "format": "ebook" });
    let manual = create_manual_edition(u, bearer, body).await;
    let id: Uuid = manual["id"].as_str().unwrap().parse().unwrap();
    put_in_series(u, bearer, id, series, json!({ "position": position })).await;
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
    let saga = create_series(&u, &u.ann, "Saga").await;
    let other = create_series(&u, &u.ann, "Another saga").await;
    let french = tome(&u, &saga, "9780140328721", "Le tome", Some(2001), 4.0).await;
    let english = tome(&u, &saga, "9780306406157", "The tome", Some(1990), 4.0).await;
    correct_edition(&u, english, json!({ "language": "eng" })).await;
    let split = tome(&u, &saga, "9780131103627", "Tome, part 1", None, 4.1).await;
    tome(&u, &other, "9780201633610", "Elsewhere", None, 4.0).await;

    let seen = answer(&u, &u.bob, french).await;
    assert_eq!(same_tome(&seen), [english]);
    let entry = &seen["same_tome"][0];
    assert_eq!(entry["edition"]["language"], "eng");
    assert_eq!(entry["edition"]["series"][0]["position"], 4.0);
    assert_eq!(entry["mine"], Value::Null);
    assert_eq!(entry["owners"], json!([]));
    assert_eq!(entry["others"], json!([]));
    assert_eq!(same_tome(&answer(&u, &u.bob, split).await), [] as [Uuid; 0]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn labels_and_unpositioned_memberships_match_nothing(pool: PgPool) {
    let u = users(pool).await;
    let saga = create_series(&u, &u.ann, "Saga").await;
    let labelled = shared_edition(&u.pool, "9780140328721", "One").await;
    let twin = shared_edition(&u.pool, "9780306406157", "Two").await;
    let bare = shared_edition(&u.pool, "9780131103627", "Three").await;
    let alone = shared_edition(&u.pool, "9780201633610", "In no Series").await;
    for edition in [labelled, twin] {
        put_in_series(&u, &u.ann, edition, &saga, json!({ "label": "HS" })).await;
    }
    put_in_series(&u, &u.ann, bare, &saga, json!({})).await;

    for edition in [labelled, bare, alone] {
        assert_eq!(answer(&u, &u.bob, edition).await["same_tome"], json!([]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_edition_matched_through_two_series_is_listed_once(pool: PgPool) {
    let u = users(pool).await;
    let saga = create_series(&u, &u.ann, "Saga").await;
    let universe = create_series(&u, &u.ann, "Universe").await;
    let asked = tome(&u, &saga, "9780140328721", "Asked", None, 2.0).await;
    let both = tome(&u, &saga, "9780306406157", "Both", Some(2000), 2.0).await;
    let one = tome(&u, &universe, "9780131103627", "One", Some(2001), 9.0).await;
    for edition in [asked, both] {
        put_in_series(&u, &u.ann, edition, &universe, json!({ "position": 9 })).await;
    }

    assert_eq!(same_tome(&answer(&u, &u.bob, asked).await), [both, one]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn same_tome_is_ordered_by_year_then_title_then_id(pool: PgPool) {
    let u = users(pool).await;
    let saga = create_series(&u, &u.ann, "Saga").await;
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
    let saga = create_series(&u, &u.ann, "Saga").await;
    let asked = tome(&u, &saga, "9780140328721", "Asked", None, 1.0).await;
    let lent = tome(&u, &saga, "9780306406157", "Lent", Some(2000), 1.0).await;
    let held = tome(&u, &saga, "9780131103627", "Held", Some(2001), 1.0).await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let dan = bearer_for(&u.app, "sub-dan", "dan@example.com", "member").await;
    let anns = add_to_library(&u, &u.ann, lent, "owned").await;
    lend(&u, &u.ann, &anns, json!({ "name": "Aunt Jo" })).await;
    let cats = add_to_library(&u, &cat, held, "owned").await;
    let dans_borrowed = add_to_library(&u, &dan, held, "borrowed").await;
    let dans_wish = add_to_library(&u, &dan, lent, "wishlist").await;
    set_display_name(&u, &cat, "Cat").await;
    set_display_name(&u, &u.admin, "Dee").await;
    let admins = add_to_library(&u, &u.admin, held, "owned").await;
    let bobs = add_to_library(&u, &u.bob, held, "owned").await;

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
    // Bob owns it, and is still not among its owners.
    assert_eq!(owner_items(second), [cats.as_str(), admins.as_str()]);
    assert_eq!(other_items(first), [(dans_wish.as_str(), "wishlist")]);
    assert_eq!(other_items(second), [(dans_borrowed.as_str(), "borrowed")]);

    // Dan's own items are `mine` only.
    let seen = answer(&u, &dan, asked).await;
    for (entry, ownership) in [(0, "wishlist"), (1, "borrowed")] {
        let entry = &seen["same_tome"][entry];
        assert_eq!(entry["mine"]["ownership"], ownership);
        assert_eq!(entry["others"], json!([]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn same_tome_has_manual_editions_for_everyone(pool: PgPool) {
    let u = users(pool).await;
    let saga = create_series(&u, &u.ann, "Saga").await;
    let shared = tome(&u, &saga, "9780140328721", "Shared", None, 1.0).await;
    let manual = manual_tome(&u, &u.ann, &saga, 1.0).await;
    add_to_library(&u, &u.ann, manual, "owned").await;

    for viewer in [&u.ann, &u.bob] {
        assert_eq!(same_tome(&answer(&u, viewer, shared).await), [manual]);
    }
    assert_eq!(same_tome(&answer(&u, &u.bob, manual).await), [shared]);
}

async fn search(u: &Users, bearer: Option<&str>, q: &str) -> (u16, Value) {
    let path = format!("/editions/owned?q={q}");
    api(&u.app, "GET", &path, bearer, None).await
}

async fn found(u: &Users, bearer: &str, q: &str) -> Value {
    let (status, body) = search(u, Some(bearer), q).await;
    assert_eq!(status, 200, "{body}");
    body
}

fn titles(answer: &Value) -> Vec<&str> {
    let books = answer["editions"].as_array().unwrap();
    books
        .iter()
        .map(|b| b["edition"]["title"].as_str().unwrap())
        .collect()
}

/// A manual Edition by one Author.
async fn written(u: &Users, title: &str, author: &str) -> Uuid {
    let body = json!({
        "title": title, "format": "physical", "authors": [{ "name": author }],
    });
    let edition = create_manual_edition(u, &u.ann, body).await;
    edition["id"].as_str().unwrap().parse().unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_search_finds_owned_books_by_title_author_or_isbn(pool: PgPool) {
    let u = users(pool).await;
    let dune = written(&u, "Dune", "Frank Herbert").await;
    add_to_library(&u, &u.ann, dune, "owned").await;
    let emma = shared_edition(&u.pool, "9780306406157", "Emma").await;
    add_to_library(&u, &u.bob, emma, "owned").await;

    for (q, title) in [
        ("dun", "Dune"),
        ("HERBERT", "Dune"),
        ("9780306406157", "Emma"),
        ("0-306-40615-2", "Emma"),
    ] {
        assert_eq!(titles(&found(&u, &u.ann, q).await), [title], "{q}");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_search_needs_a_login_and_blank_text_finds_nothing(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    add_to_library(&u, &u.ann, edition, "owned").await;

    assert_eq!(search(&u, None, "book").await.0, 401);
    for q in ["", "%20%20", "%3F%21", "zebra"] {
        assert_eq!(
            found(&u, &u.bob, q).await,
            json!({ "editions": [], "more": false }),
            "{q}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_is_found_with_every_owner_the_caller_included(pool: PgPool) {
    let u = users(pool).await;
    let edition = shared_edition(&u.pool, "9780140328721", "A Book").await;
    let cat = bearer_for(&u.app, "sub-cat", "cat@example.com", "member").await;
    let dan = bearer_for(&u.app, "sub-dan", "dan@example.com", "member").await;
    set_display_name(&u, &u.ann, "Ann").await;
    set_display_name(&u, &u.bob, "Bob").await;
    // Nameless, and first to add theirs.
    let nameless = add_to_library(&u, &u.admin, edition, "owned").await;
    let bobs = add_to_library(&u, &u.bob, edition, "owned").await;
    let anns = add_to_library(&u, &u.ann, edition, "owned").await;
    add_to_library(&u, &cat, edition, "borrowed").await;
    add_to_library(&u, &dan, edition, "wishlist").await;
    let loan = lend(&u, &u.ann, &anns, json!({ "name": "Aunt Jo" })).await;

    let answer = found(&u, &u.bob, "book").await;
    let book = &answer["editions"][0];
    assert_eq!(book["edition"]["id"], json!(edition));
    assert_eq!(owner_items(book), [&anns, &bobs, &nameless]);
    assert_eq!(
        book["owners"][0],
        json!({
            "user": { "id": user_id(&u, &u.ann).await, "display_name": "Ann" },
            "library_id": library_id(&u, &u.ann).await,
            "item_id": anns,
            "lent": true,
        })
    );
    assert_eq!(book["owners"][1]["lent"], false);

    return_loan(&u, &u.ann, &loan).await;
    let answer = found(&u, &u.bob, "book").await;
    assert_eq!(answer["editions"][0]["owners"][0]["lent"], false);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_book_only_borrowed_or_wished_for_is_not_found(pool: PgPool) {
    let u = users(pool).await;
    for (isbn, ownership) in [("9780140328721", "borrowed"), ("9780306406157", "wishlist")] {
        let edition = shared_edition(&u.pool, isbn, "A Book").await;
        add_to_library(&u, &u.ann, edition, ownership).await;
    }
    shared_edition(&u.pool, "9780131103627", "A Book nobody has").await;

    assert_eq!(found(&u, &u.ann, "book").await["editions"], json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn books_are_sorted_by_title_ignoring_case_and_accents_then_id(pool: PgPool) {
    let u = users(pool).await;
    let mut ids = Vec::new();
    // The years run against the titles.
    for (isbn, title, year) in [
        ("9780140328721", "Saga zoo", 1990),
        ("9780306406157", "saga Été", 2000),
        ("9780131103627", "Saga eve", 2010),
        ("9780201633610", "Saga apple", 2020),
        ("9780596007126", "Saga apple", 1980),
    ] {
        let edition = shared_edition(&u.pool, isbn, title).await;
        correct_edition(&u, edition, json!({ "publication_year": year })).await;
        add_to_library(&u, &u.ann, edition, "owned").await;
        ids.push(edition);
    }

    let answer = found(&u, &u.bob, "saga").await;
    let seen: Vec<&str> = answer["editions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["edition"]["id"].as_str().unwrap())
        .collect();
    let expected = [ids[3], ids[4], ids[1], ids[2], ids[0]].map(|id| id.to_string());
    assert_eq!(seen, expected);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn at_most_50_owned_books_are_answered_and_more_are_flagged(pool: PgPool) {
    let u = users(pool).await;
    // Unowned matches that would come first by title.
    let unowned = "INSERT INTO editions (id, title, format, source, created_at)
         SELECT gen_random_uuid(), 'Book 000', 'physical', 'manual', now()
         FROM generate_series(1, 60)";
    sqlx::query(unowned).execute(&u.pool).await.unwrap();
    for n in 1..=50 {
        let edition = written(&u, &format!("Book {n:03}"), "Anon").await;
        add_to_library(&u, &u.ann, edition, "owned").await;
    }
    let all = found(&u, &u.bob, "book").await;
    assert_eq!(titles(&all).len(), 50);
    assert_eq!(all["more"], false);

    let last = written(&u, "Book 051", "Anon").await;
    add_to_library(&u, &u.ann, last, "owned").await;
    let cut = found(&u, &u.bob, "book").await;
    assert_eq!(cut["more"], true);
    let seen = titles(&cut);
    assert_eq!(seen.len(), 50);
    assert_eq!((seen[0], seen[49]), ("Book 001", "Book 050"));
}
