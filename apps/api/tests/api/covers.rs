//! A cover for an Edition imported from Audible.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path, query_param},
};

/// An Edition imported from Audible.
async fn imported(u: &Users, asin: &str, title: &str, author: &str) -> Value {
    let body = json!({ "title": title, "authors": [author] });
    let (status, edition) = api(
        &u.app,
        "PUT",
        &format!("/editions/by-asin/{asin}"),
        Some(&u.ann),
        Some(body),
    )
    .await;
    assert_eq!(status, 201, "{edition}");
    edition
}

async fn find(u: &Users, edition: &Value) -> (u16, Value) {
    let path = format!("/editions/{}/cover", edition["id"].as_str().unwrap());
    api(&u.app, "POST", &path, Some(&u.bob), None).await
}

async fn open_library(u: &Users, answer: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/openlibrary/search.json"))
        .and(query_param("title", "Kindred"))
        .respond_with(answer)
        .mount(&u.app.mock)
        .await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn only_a_book_of_the_same_title_and_author_gives_its_cover(pool: PgPool) {
    let u = users(pool).await;
    let edition = imported(
        &u,
        "B000000001",
        "Kindred (Full-Cast Edition)",
        "Octavia E. Butler",
    )
    .await;
    let docs = json!({ "docs": [
        { "title": "Kindred", "author_name": ["Somebody Else"], "cover_i": 1 },
        { "title": "Kindred Spirits", "author_name": ["Octavia E. Butler"], "cover_i": 2 },
        { "title": "Kindred", "author_name": ["Octavia E. Butler"] },
        { "title": "Kindred: A Novel", "author_name": ["O. Butler"], "cover_i": 4 },
    ] });
    open_library(&u, ResponseTemplate::new(200).set_body_json(docs)).await;

    let (status, found) = find(&u, &edition).await;

    assert_eq!(status, 200, "{found}");
    assert_eq!(
        found["cover_url"],
        "https://covers.openlibrary.org/b/id/4-L.jpg"
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_cover_another_edition_holds_is_borrowed_and_one_held_is_never_replaced(pool: PgPool) {
    let u = users(pool).await;
    let print = create_manual_edition(
        &u,
        &u.ann,
        json!({ "title": "Kindred", "format": "physical", "authors": [{ "name": "Octavia E. Butler" }], "cover_url": "https://example.org/kindred.jpg" }),
    )
    .await;
    let edition = imported(&u, "B000000001", "Kindred", "Octavia E. Butler").await;

    let (status, found) = find(&u, &edition).await;
    assert_eq!(status, 200, "{found}");
    assert_eq!(found["cover_url"], "https://example.org/kindred.jpg");

    // Open Library is not asked about either, and neither changes.
    for held in [&found, &print] {
        let (_, again) = find(&u, held).await;
        assert_eq!(again["cover_url"], "https://example.org/kindred.jpg");
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn nothing_found_leaves_it_blank_and_an_unreachable_provider_says_so(pool: PgPool) {
    let u = users(pool).await;
    let edition = imported(&u, "B000000001", "Kindred", "Octavia E. Butler").await;
    open_library(
        &u,
        ResponseTemplate::new(200).set_body_json(json!({ "docs": [] })),
    )
    .await;
    let (status, found) = find(&u, &edition).await;
    assert_eq!(
        (status, &found["cover_url"]),
        (200, &Value::Null),
        "{found}"
    );

    u.app.mock.reset().await;
    open_library(&u, ResponseTemplate::new(503)).await;
    let (status, problem) = find(&u, &edition).await;
    assert_eq!(
        (status, &problem["code"]),
        (502, &json!("upstream")),
        "{problem}"
    );
}
