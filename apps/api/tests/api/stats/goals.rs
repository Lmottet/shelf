//! The Reading goal routes.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

fn path(year: i64) -> String {
    format!("/me/reading-goals/{year}")
}

async fn set(u: &Users, bearer: Option<&str>, year: i64, body: Value) -> (u16, Value) {
    api(&u.app, "PUT", &path(year), bearer, Some(body)).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_sets_replaces_and_backdates_a_goal(pool: PgPool) {
    let u = users(pool).await;

    let books = json!({ "unit": "books", "target": 20 });
    let (status, goal) = set(&u, Some(&u.ann), 2026, books).await;
    assert_eq!(status, 200, "{goal}");
    assert_eq!(goal, json!({ "year": 2026, "unit": "books", "target": 20 }));

    let pages = json!({ "unit": "pages", "target": 5000 });
    let (status, goal) = set(&u, Some(&u.ann), 2026, pages).await;
    assert_eq!(status, 200, "{goal}");
    assert_eq!(
        goal,
        json!({ "year": 2026, "unit": "pages", "target": 5000 })
    );

    let past = json!({ "unit": "books", "target": 1 });
    let (status, goal) = set(&u, Some(&u.ann), 1999, past).await;
    assert_eq!(status, 200, "{goal}");
    assert_eq!(goal, json!({ "year": 1999, "unit": "books", "target": 1 }));
}

async fn remove(u: &Users, bearer: Option<&str>, year: i64) -> (u16, Value) {
    api(&u.app, "DELETE", &path(year), bearer, None).await
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_goal_answers_204_whether_or_not_there_was_one(pool: PgPool) {
    let u = users(pool).await;
    let goal = json!({ "unit": "books", "target": 20 });
    let (status, body) = set(&u, Some(&u.ann), 2026, goal).await;
    assert_eq!(status, 200, "{body}");

    for _ in 0..2 {
        let (status, body) = remove(&u, Some(&u.ann), 2026).await;
        assert_eq!(status, 204, "{body}");
    }
    assert_eq!(stored(&u.pool).await, vec![]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn setting_and_removing_need_a_signed_in_user(pool: PgPool) {
    let u = users(pool).await;
    let goal = json!({ "unit": "books", "target": 20 });
    let (status, body) = set(&u, None, 2026, goal).await;
    assert_eq!(status, 401, "{body}");
    let (status, body) = remove(&u, None, 2026).await;
    assert_eq!(status, 401, "{body}");
}

/// Every stored goal, by owner's email then year. Only a year's stats show one.
async fn stored(pool: &PgPool) -> Vec<(String, i32, String, i32)> {
    sqlx::query_as(
        "SELECT u.email::text, g.year, g.unit, g.target
         FROM reading_goals g JOIN users u ON u.id = g.user_id
         ORDER BY u.email, g.year",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

fn row(email: &str, year: i32, unit: &str, target: i32) -> (String, i32, String, i32) {
    (email.to_string(), year, unit.to_string(), target)
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_goal_touches_only_its_own_user_and_year(pool: PgPool) {
    let u = users(pool).await;
    for (bearer, year, target) in [(&u.bob, 2026, 7), (&u.ann, 2025, 3), (&u.ann, 2026, 20)] {
        let goal = json!({ "unit": "books", "target": target });
        let (status, body) = set(&u, Some(bearer), year, goal).await;
        assert_eq!(status, 200, "{body}");
    }
    let bobs = row("bob@example.com", 2026, "books", 7);
    let older = row("ann@example.com", 2025, "books", 3);

    let pages = json!({ "unit": "pages", "target": 900 });
    let (status, body) = set(&u, Some(&u.ann), 2026, pages).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        stored(&u.pool).await,
        vec![
            older.clone(),
            row("ann@example.com", 2026, "pages", 900),
            bobs.clone()
        ]
    );

    let (status, body) = remove(&u, Some(&u.ann), 2026).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(stored(&u.pool).await, vec![older, bobs]);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_year_or_target_out_of_bounds_is_refused_naming_it(pool: PgPool) {
    let u = users(pool).await;
    let books = |target: i64| json!({ "unit": "books", "target": target });
    let pages = |target: i64| json!({ "unit": "pages", "target": target });

    for year in [1, 9999] {
        for goal in [books(10_000), pages(10_000_000)] {
            let (status, body) = set(&u, Some(&u.ann), year, goal).await;
            assert_eq!(status, 200, "{body}");
        }
    }

    let year_range = "year must be between 1 and 9999";
    let books_range = "target must be between 1 and 10000 books";
    let pages_range = "target must be between 1 and 10000000 pages";
    for (year, goal, detail) in [
        (0, books(1), year_range),
        (10_000, books(1), year_range),
        (99_999_999_999, books(1), year_range),
        (2026, books(0), books_range),
        (2026, books(-1), books_range),
        (2026, books(10_001), books_range),
        (2026, pages(0), pages_range),
        (2026, pages(10_000_001), pages_range),
        (2026, books(3_000_000_000), books_range),
    ] {
        let (status, e) = set(&u, Some(&u.ann), year, goal).await;
        assert_eq!(
            (status, &e["code"], &e["detail"]),
            (422, &json!("validation"), &json!(detail)),
            "{e}"
        );
    }
    for year in [0, 10_000, 99_999_999_999] {
        let (status, e) = remove(&u, Some(&u.ann), year).await;
        assert_eq!((status, &e["detail"]), (422, &json!(year_range)), "{e}");
    }

    for goal in [
        json!({ "unit": "hours", "target": 1 }),
        json!({ "unit": "books", "target": 1, "year": 2025 }),
        json!({ "unit": "books" }),
    ] {
        let (status, e) = set(&u, Some(&u.ann), 2026, goal).await;
        assert_eq!((status, &e["code"]), (422, &json!("validation")), "{e}");
    }
    // Only the four goals at the bounds, two of them replaced.
    assert_eq!(stored(&u.pool).await.len(), 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_removes_their_goals(pool: PgPool) {
    let u = users(pool).await;
    for bearer in [&u.ann, &u.bob] {
        let goal = json!({ "unit": "books", "target": 20 });
        let (status, body) = set(&u, Some(bearer), 2026, goal).await;
        assert_eq!(status, 200, "{body}");
    }
    let (status, me) = api(&u.app, "GET", "/me", Some(&u.ann), None).await;
    assert_eq!(status, 200, "{me}");
    let path = format!("/users/{}", me["id"].as_str().unwrap());

    let (status, body) = api(&u.app, "DELETE", &path, Some(&u.admin), None).await;

    assert_eq!(status, 204, "{body}");
    assert_eq!(
        stored(&u.pool).await,
        vec![row("bob@example.com", 2026, "books", 20)]
    );
}
