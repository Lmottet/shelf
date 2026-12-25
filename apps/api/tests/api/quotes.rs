//! Quotes: passages a User copies into their own Library Items.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Ann's (or Bob's) Library Item for a fresh shared Edition.
async fn add_item(u: &Users, bearer: &str, isbn: &str, ownership: &str) -> String {
    let edition = shared_edition(&u.pool, isbn, "Book").await;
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

const BOOK: &str = "9780140328721";
const OTHER_BOOK: &str = "9780306406157";

fn path(item: &str) -> String {
    format!("/me/library/items/{item}/quotes")
}

fn one(item: &str, quote: &str) -> String {
    format!("/me/library/items/{item}/quotes/{quote}")
}

async fn add(u: &Users, bearer: Option<&str>, item: &str, body: Value) -> (u16, Value) {
    api(&u.app, "POST", &path(item), bearer, Some(body)).await
}

/// Add a Quote that must be accepted.
async fn added(u: &Users, item: &str, body: Value) -> Value {
    let (status, quote) = add(u, Some(&u.ann), item, body).await;
    assert_eq!(status, 201, "{quote}");
    quote
}

async fn list(u: &Users, bearer: Option<&str>, item: &str) -> (u16, Value) {
    api(&u.app, "GET", &path(item), bearer, None).await
}

async fn edit(
    u: &Users,
    bearer: Option<&str>,
    item: &str,
    quote: &str,
    body: Value,
) -> (u16, Value) {
    api(&u.app, "PATCH", &one(item, quote), bearer, Some(body)).await
}

async fn remove(u: &Users, bearer: Option<&str>, item: &str, quote: &str) -> (u16, Value) {
    api(&u.app, "DELETE", &one(item, quote), bearer, None).await
}

fn id(quote: &Value) -> &str {
    quote["id"].as_str().unwrap()
}

async fn stored(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM quotes")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_adds_quotes_and_lists_them_newest_first(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;

    let first = added(&u, &item, json!({ "text": "  So it goes.  " })).await;
    let id_: uuid::Uuid = id(&first).parse().unwrap();
    assert_eq!(id_.get_version_num(), 7);
    assert_eq!(first["library_item_id"], item.as_str());
    assert_eq!(first["text"], "So it goes.");
    assert_eq!(first["location"], json!(null));
    assert_eq!(first["comment"], json!(null));
    assert_eq!(first["spoiler"], false);
    assert!(first["created_at"].is_string());

    u.app.clock.advance(time::Duration::minutes(1));
    let second = added(
        &u,
        &item,
        json!({
            "text": "Call me Ishmael.",
            "location": { "kind": "chapter", "number": 1 },
            "comment": "the opening",
            "spoiler": true,
        }),
    )
    .await;
    assert_eq!(
        second["location"],
        json!({ "kind": "chapter", "number": 1 })
    );
    assert_eq!(second["comment"], "the opening");
    assert_eq!(second["spoiler"], true);
    // The same instant: the id, which is newer, breaks the tie.
    let third = added(&u, &item, json!({ "text": "Third." })).await;

    let (status, quotes) = list(&u, Some(&u.ann), &item).await;
    assert_eq!(status, 200, "{quotes}");
    assert_eq!(quotes, json!([third, second, first]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_quote_is_1_000_characters_at_most_and_never_blank(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;

    // Characters, not bytes, counted after trimming.
    let longest = "é".repeat(1_000);
    let kept = added(&u, &item, json!({ "text": format!(" {longest}\n") })).await;
    assert_eq!(kept["text"], longest.as_str());

    for text in ["é".repeat(1_001), String::new(), " \n\t ".into()] {
        let (status, e) = add(&u, Some(&u.ann), &item, json!({ "text": text })).await;
        assert_eq!((status, &e["code"]), (422, &json!("quote_text")), "{e}");
        let (status, e) = edit(&u, Some(&u.ann), &item, id(&kept), json!({ "text": text })).await;
        assert_eq!((status, &e["code"]), (422, &json!("quote_text")), "{e}");
    }
    assert_eq!(stored(&u.pool).await, 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_location_is_a_kind_and_a_number_in_range(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;

    for (kind, number) in [("page", 1), ("chapter", 100_000)] {
        let location = json!({ "kind": kind, "number": number });
        let q = added(&u, &item, json!({ "text": "x", "location": location })).await;
        assert_eq!(q["location"], location);
    }
    for location in [
        json!({ "kind": "page" }),
        json!({ "number": 3 }),
        json!({ "kind": "page", "number": null }),
        json!({ "kind": null, "number": 3 }),
        json!({ "kind": "percent", "number": 3 }),
        json!({ "kind": "page", "number": 0 }),
        json!({ "kind": "page", "number": -1 }),
        json!({ "kind": "page", "number": 100_001 }),
        json!({ "kind": "page", "number": 1.5 }),
        json!({ "kind": "page", "number": 3, "other": 1 }),
    ] {
        let body = json!({ "text": "x", "location": location });
        let (status, e) = add(&u, Some(&u.ann), &item, body).await;
        assert_eq!(status, 422, "{location}: {e}");
        let body = json!({ "location": location });
        let (status, e) = edit(&u, Some(&u.ann), &item, id(&quote), body).await;
        assert_eq!(status, 422, "{location}: {e}");
    }
    assert_eq!(stored(&u.pool).await, 3);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_comment_is_as_long_as_item_notes_at_most(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let longest = "é".repeat(20_000);
    let quote = added(&u, &item, json!({ "text": "x", "comment": longest })).await;

    let too_long = "é".repeat(20_001);
    let body = json!({ "text": "x", "comment": too_long });
    let (status, e) = add(&u, Some(&u.ann), &item, body).await;
    assert_eq!(status, 422, "{e}");
    let body = json!({ "comment": too_long });
    let (status, e) = edit(&u, Some(&u.ann), &item, id(&quote), body).await;
    assert_eq!(status, 422, "{e}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_edits_clears_and_removes_a_quote(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let quote = added(
        &u,
        &item,
        json!({
            "text": "So it goes.",
            "location": { "kind": "page", "number": 12 },
            "comment": "why",
        }),
    )
    .await;
    u.app.clock.advance(time::Duration::minutes(1));

    // Absent fields stay.
    let (status, q) = edit(
        &u,
        Some(&u.ann),
        &item,
        id(&quote),
        json!({ "spoiler": true }),
    )
    .await;
    assert_eq!(status, 200, "{q}");
    let mut want = quote.clone();
    want["spoiler"] = json!(true);
    assert_eq!(q, want, "the capture date does not move");

    let body = json!({
        "text": " Poo-tee-weet? ",
        "location": { "kind": "chapter", "number": 2 },
        "comment": "a bird",
        "spoiler": false,
    });
    let (status, q) = edit(&u, Some(&u.ann), &item, id(&quote), body).await;
    assert_eq!(status, 200, "{q}");
    assert_eq!(q["text"], "Poo-tee-weet?");
    assert_eq!(q["location"], json!({ "kind": "chapter", "number": 2 }));
    assert_eq!(q["comment"], "a bird");
    assert_eq!(q["spoiler"], false);

    let body = json!({ "location": null, "comment": null });
    let (status, q) = edit(&u, Some(&u.ann), &item, id(&quote), body).await;
    assert_eq!(status, 200, "{q}");
    assert_eq!(q["location"], json!(null));
    assert_eq!(q["comment"], json!(null));
    assert_eq!(q["text"], "Poo-tee-weet?");
    assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([q]));

    for body in [json!({ "text": null }), json!({ "spoiler": null })] {
        let (status, e) = edit(&u, Some(&u.ann), &item, id(&quote), body).await;
        assert_eq!(status, 422, "{e}");
    }

    let (status, _) = remove(&u, Some(&u.ann), &item, id(&quote)).await;
    assert_eq!(status, 204);
    assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([]));
    let (status, _) = remove(&u, Some(&u.ann), &item, id(&quote)).await;
    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn quotes_stay_from_wishlist_to_owned_and_go_with_the_item(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "wishlist").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;

    let body = json!({ "ownership": "owned" });
    let item_path = format!("/me/library/items/{item}");
    let (status, _) = api(&u.app, "PATCH", &item_path, Some(&u.ann), Some(body)).await;
    assert_eq!(status, 200);
    assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([quote]));

    let (status, _) = api(&u.app, "DELETE", &item_path, Some(&u.ann), None).await;
    assert_eq!(status, 204);
    assert_eq!(stored(&u.pool).await, 0);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_borrowed_items_quote_is_kept_when_its_ownership_changes(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "borrowed").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;

    let item_path = format!("/me/library/items/{item}");
    for ownership in ["owned", "wishlist", "borrowed"] {
        let body = Some(json!({ "ownership": ownership }));
        let (status, _) = api(&u.app, "PATCH", &item_path, Some(&u.ann), body).await;
        assert_eq!(status, 200);
        assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([quote]));
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn every_quote_route_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;

    assert_eq!(list(&u, None, &item).await.0, 401);
    assert_eq!(add(&u, None, &item, json!({ "text": "x" })).await.0, 401);
    let body = json!({ "text": "x" });
    assert_eq!(edit(&u, None, &item, id(&quote), body).await.0, 401);
    assert_eq!(remove(&u, None, &item, id(&quote)).await.0, 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_item_or_quote_is_not_found(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;
    let bobs = add_item(&u, &u.bob, OTHER_BOOK, "owned").await;

    assert_eq!(list(&u, Some(&u.bob), &item).await.0, 404);
    let body = json!({ "text": "x" });
    assert_eq!(add(&u, Some(&u.bob), &item, body.clone()).await.0, 404);
    // Through Ann's item, and through Bob's own.
    for through in [&item, &bobs] {
        let (status, _) = edit(&u, Some(&u.bob), through, id(&quote), body.clone()).await;
        assert_eq!(status, 404);
        let (status, _) = remove(&u, Some(&u.bob), through, id(&quote)).await;
        assert_eq!(status, 404);
    }
    assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([quote]));
    assert_eq!(list(&u, Some(&u.bob), &bobs).await.1, json!([]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_quote_is_not_reached_through_another_of_your_items(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let other = add_item(&u, &u.ann, OTHER_BOOK, "owned").await;
    let quote = added(&u, &item, json!({ "text": "So it goes." })).await;

    let body = json!({ "text": "x" });
    let (status, _) = edit(&u, Some(&u.ann), &other, id(&quote), body).await;
    assert_eq!(status, 404);
    let (status, _) = remove(&u, Some(&u.ann), &other, id(&quote)).await;
    assert_eq!(status, 404);
    assert_eq!(list(&u, Some(&u.ann), &other).await.1, json!([]));
    assert_eq!(list(&u, Some(&u.ann), &item).await.1, json!([quote]));
}

async fn own(u: &Users, bearer: Option<&str>) -> (u16, Value) {
    api(&u.app, "GET", "/me/library/quotes", bearer, None).await
}

async fn viewed(u: &Users, bearer: Option<&str>, library: &str, item: &str) -> (u16, Value) {
    let path = format!("/libraries/{library}/items/{item}/quotes");
    api(&u.app, "GET", &path, bearer, None).await
}

/// The id of a User's Library.
async fn library_id(u: &Users, bearer: &str) -> String {
    let (status, library) = api(&u.app, "GET", "/me/library", Some(bearer), None).await;
    assert_eq!(status, 200, "{library}");
    library["id"].as_str().unwrap().to_string()
}

async fn set_visibility(u: &Users, bearer: &str, visibility: &str) {
    let body = json!({ "visibility": visibility });
    let (status, e) = api(&u.app, "PATCH", "/me/library", Some(bearer), Some(body)).await;
    assert_eq!(status, 200, "{e}");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_reads_all_their_quotes_each_with_its_edition(pool: PgPool) {
    let u = users(pool).await;
    assert_eq!(own(&u, Some(&u.ann)).await, (200, json!([])));

    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let other = add_item(&u, &u.ann, OTHER_BOOK, "wishlist").await;
    let first = added(&u, &item, json!({ "text": "First.", "comment": "why" })).await;
    u.app.clock.advance(time::Duration::minutes(1));
    let second = added(&u, &other, json!({ "text": "Second." })).await;
    u.app.clock.advance(time::Duration::minutes(1));
    let third = added(&u, &item, json!({ "text": "Third." })).await;
    // The same instant: the newer id breaks the tie.
    let fourth = added(&u, &other, json!({ "text": "Fourth." })).await;
    // Bob has a Quote on the same Edition.
    let (status, bobs) = api(
        &u.app,
        "POST",
        "/me/library/items",
        Some(&u.bob),
        Some(json!({
            "edition_id": edition_of(&u, &item).await,
            "ownership": "owned",
        })),
    )
    .await;
    assert_eq!(status, 201, "{bobs}");
    let body = json!({ "text": "Bob's." });
    let (status, bobs) = add(&u, Some(&u.bob), bobs["id"].as_str().unwrap(), body).await;
    assert_eq!(status, 201, "{bobs}");

    let with_edition = async |quote: &Value, item: &str| {
        let mut want = quote.clone();
        let path = format!("/editions/{}", edition_of(&u, item).await);
        let (status, edition) = api(&u.app, "GET", &path, Some(&u.ann), None).await;
        assert_eq!(status, 200, "{edition}");
        want["edition"] = edition;
        want
    };
    let (status, quotes) = own(&u, Some(&u.ann)).await;
    assert_eq!(status, 200, "{quotes}");
    assert_eq!(
        quotes,
        json!([
            with_edition(&fourth, &other).await,
            with_edition(&third, &item).await,
            with_edition(&second, &other).await,
            with_edition(&first, &item).await,
        ])
    );
}

async fn edition_of(u: &Users, item: &str) -> String {
    let id: uuid::Uuid = item.parse().unwrap();
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT edition_id FROM library_items WHERE id = $1")
        .bind(id)
        .fetch_one(&u.pool)
        .await
        .unwrap()
        .to_string()
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_member_reads_the_item_quotes_of_a_visible_library_without_comments(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    let bare = add_item(&u, &u.ann, OTHER_BOOK, "owned").await;
    let first = added(
        &u,
        &item,
        json!({
            "text": "So it goes.",
            "location": { "kind": "page", "number": 12 },
            "comment": "private",
            "spoiler": true,
        }),
    )
    .await;
    u.app.clock.advance(time::Duration::minutes(1));
    let second = added(&u, &item, json!({ "text": "Poo-tee-weet?" })).await;
    set_visibility(&u, &u.ann, "visible").await;
    let library = library_id(&u, &u.ann).await;

    let mut want = json!([second, first]);
    for quote in want.as_array_mut().unwrap() {
        assert!(quote.as_object_mut().unwrap().remove("comment").is_some());
    }
    // The owner gets the viewer's shape here too.
    for viewer in [&u.bob, &u.admin, &u.ann] {
        let (status, quotes) = viewed(&u, Some(viewer), &library, &item).await;
        assert_eq!(status, 200, "{quotes}");
        assert_eq!(quotes, want);
    }
    assert_eq!(
        viewed(&u, Some(&u.bob), &library, &bare).await,
        (200, json!([]))
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_private_or_unknown_library_and_a_foreign_item_are_not_found(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    added(&u, &item, json!({ "text": "So it goes." })).await;
    let anns = library_id(&u, &u.ann).await;
    let bobs = library_id(&u, &u.bob).await;
    set_visibility(&u, &u.bob, "visible").await;
    let unknown = uuid::Uuid::now_v7().to_string();

    let mut refusals = vec![];
    for (viewer, library, item) in [
        // Private, for another User and an Admin alike.
        (&u.bob, &anns, &item),
        (&u.admin, &anns, &item),
        (&u.bob, &unknown, &item),
        // Ann's private item asked for through a visible Library.
        (&u.bob, &bobs, &item),
        (&u.bob, &bobs, &unknown),
    ] {
        let (status, mut e) = viewed(&u, Some(viewer), library, item).await;
        assert_eq!(status, 404, "{e}");
        e.as_object_mut().unwrap().remove("request_id");
        refusals.push(e);
    }
    assert!(refusals.windows(2).all(|w| w[0] == w[1]), "{refusals:?}");

    // Her own item through another Library, both hers to read.
    assert_eq!(viewed(&u, Some(&u.ann), &bobs, &item).await.0, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_quotes_needs_a_login(pool: PgPool) {
    let u = users(pool).await;
    let item = add_item(&u, &u.ann, BOOK, "owned").await;
    set_visibility(&u, &u.ann, "visible").await;
    let library = library_id(&u, &u.ann).await;

    assert_eq!(own(&u, None).await.0, 401);
    assert_eq!(viewed(&u, None, &library, &item).await.0, 401);
}
