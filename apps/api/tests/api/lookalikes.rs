//! The Authors and Series an Admin may want to merge: names that read alike.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn names(groups: &Value) -> Vec<Vec<(&str, i64)>> {
    groups
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            group
                .as_array()
                .unwrap()
                .iter()
                .map(|one| {
                    (
                        one["name"].as_str().unwrap(),
                        one["books"].as_i64().unwrap(),
                    )
                })
                .collect()
        })
        .collect()
}

#[sqlx::test]
async fn names_apart_only_by_spacing_and_the_like_are_grouped(pool: PgPool) {
    let u = users(pool).await;
    for (title, author) in [
        ("One", "J.K. Rowling"),
        ("Two", "Joanne Rowling"),
        ("Three", "Robin Hobb"),
    ] {
        let body = json!({ "title": title, "format": "ebook", "authors": [{ "name": author }] });
        create_manual_edition(&u, &u.ann, body).await;
    }
    // Typed, both spellings would be one Author: a namesake comes of a rename, or of old rows.
    let (_, found) = api(&u.app, "GET", "/authors?q=joanne", Some(&u.ann), None).await;
    let path = format!("/authors/{}", found[0]["id"].as_str().unwrap());
    let body = json!({ "name": "J. K. Rowling" });
    let (status, body) = api(&u.app, "PATCH", &path, Some(&u.admin), Some(body)).await;
    assert_eq!(status, 200, "{body}");
    for name in ["The Farseer Trilogy", "Farseer Trilogy", "Tides"] {
        let (status, body) = api(
            &u.app,
            "POST",
            "/series",
            Some(&u.ann),
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, 201, "{body}");
    }

    let (status, authors) = api(&u.app, "GET", "/authors/lookalikes", Some(&u.admin), None).await;
    assert_eq!(status, 200, "{authors}");
    assert_eq!(
        names(&authors),
        [[("J. K. Rowling", 1), ("J.K. Rowling", 1)]]
    );

    let (status, series) = api(&u.app, "GET", "/series/lookalikes", Some(&u.admin), None).await;
    assert_eq!(status, 200, "{series}");
    assert_eq!(
        names(&series),
        [[("Farseer Trilogy", 0), ("The Farseer Trilogy", 0)]]
    );

    let (status, _) = api(&u.app, "GET", "/authors/lookalikes", Some(&u.ann), None).await;
    assert_eq!(status, 403);
}
