//! An Admin listing and removing Users, over the real HTTP surface.

use crate::support::*;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Create everything a User can own, and return their id.
async fn fill(app: &TestApp, admin: &str, bearer: &str) -> String {
    let (_, me) = api(app, "GET", "/me", Some(bearer), None).await;
    let shared = shared_edition(&app.db, "9780306406157", "Shared").await;

    let (status, manual) = api(
        app,
        "POST",
        "/editions",
        Some(bearer),
        Some(json!({ "title": "Mine", "format": "physical" })),
    )
    .await;
    assert_eq!(status, 201, "{manual}");
    let (_, tag) = api(
        app,
        "POST",
        "/tags",
        Some(admin),
        Some(json!({ "name": "Cosy", "is_spoiler": false, "color": "#112233" })),
    )
    .await;

    for edition in [json!(shared), manual["id"].clone()] {
        let (status, item) = api(
            app,
            "POST",
            "/me/library/items",
            Some(bearer),
            Some(json!({ "edition_id": edition, "ownership": "owned" })),
        )
        .await;
        assert_eq!(status, 201, "{item}");
        let item = item["id"].as_str().unwrap();
        let (status, _) = api(
            app,
            "POST",
            &format!("/me/library/items/{item}/readings"),
            Some(bearer),
            Some(json!({ "started_on": "2026-01-01" })),
        )
        .await;
        assert_eq!(status, 201);
        let tag = tag["id"].as_str().unwrap();
        let (status, _) = api(
            app,
            "PUT",
            &format!("/me/library/items/{item}/tags/{tag}"),
            Some(bearer),
            None,
        )
        .await;
        assert!(status < 300, "{status}");
    }
    let (status, _) = api(
        app,
        "POST",
        "/tag-suggestions",
        Some(bearer),
        Some(json!({ "name": "Grim" })),
    )
    .await;
    assert_eq!(status, 201);
    me["id"].as_str().unwrap().to_string()
}

async fn count(app: &TestApp, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(&app.db).await.unwrap()
}

/// Rows in every table a User owns something in.
async fn owned(app: &TestApp) -> [i64; 8] {
    [
        count(app, "SELECT count(*) FROM users").await,
        count(app, "SELECT count(*) FROM sessions").await,
        count(app, "SELECT count(*) FROM libraries").await,
        count(app, "SELECT count(*) FROM library_items").await,
        count(app, "SELECT count(*) FROM readings").await,
        count(app, "SELECT count(*) FROM item_tags").await,
        count(app, "SELECT count(*) FROM tag_suggestions").await,
        count(
            app,
            "SELECT count(*) FROM editions WHERE created_by IS NOT NULL",
        )
        .await,
    ]
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_lists_users(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    bearer_for(&app, "sub-m", "m@example.com", "member").await;

    let (status, users) = api(&app, "GET", "/users", Some(&admin), None).await;

    assert_eq!(status, 200);
    let seen: Vec<(&Value, &Value)> = users
        .as_array()
        .unwrap()
        .iter()
        .map(|u| (&u["email"], &u["role"]))
        .collect();
    assert_eq!(
        seen,
        [
            (&json!("admin@example.com"), &json!("admin")),
            (&json!("m@example.com"), &json!("member")),
        ]
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_a_user_leaves_nothing_of_theirs(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app).await;
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let (status, _) = api(
        &app,
        "POST",
        "/invitations",
        Some(&admin),
        Some(json!({ "email": "m@example.com" })),
    )
    .await;
    assert_eq!(status, 201);
    // Joins through the Invitation, as a real member would.
    let cookie = session_for(&app, &google, "sub-m", "m@example.com").await;
    // The cookie and the bearer header carry the same token.
    let member = cookie.trim_start_matches("shelf_session=").to_string();
    let id = fill(&app, &admin, &member).await;

    let (status, _) = api(&app, "DELETE", &format!("/users/{id}"), Some(&admin), None).await;

    assert_eq!(status, 204);
    // Only the Admin, their Session and their Library are left.
    assert_eq!(owned(&app).await, [1, 1, 1, 0, 0, 0, 0, 0]);
    // Editions are everyone's, the one they typed in included.
    assert_eq!(count(&app, "SELECT count(*) FROM editions").await, 2);
    let (status, _) = api(&app, "GET", "/me", Some(&member), None).await;
    assert_eq!(status, 401);
    assert_eq!(
        count(
            &app,
            "SELECT count(*) FROM invitations WHERE status = 'revoked'"
        )
        .await,
        1
    );
    let res = web_login(&app, &google, IdToken::new("sub-m", "m@example.com")).await;
    assert!(cookie_pair(&res, "shelf_session").is_none());
    // Invited again, they can join again.
    let (status, _) = api(
        &app,
        "POST",
        "/invitations",
        Some(&admin),
        Some(json!({ "email": "m@example.com" })),
    )
    .await;
    assert_eq!(status, 201);
    session_for(&app, &google, "sub-m", "m@example.com").await;
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_and_removing_require_login_and_an_admin(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let member = bearer_for(&app, "sub-m", "m@example.com", "member").await;
    bearer_for(&app, "sub-o", "o@example.com", "member").await;
    let other: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE google_sub = 'sub-o'")
        .fetch_one(&app.db)
        .await
        .unwrap();
    let path = format!("/users/{other}");

    for (bearer, refused) in [(None, 401), (Some(member.as_str()), 403)] {
        let (status, _) = api(&app, "GET", "/users", bearer, None).await;
        assert_eq!(status, refused);
        let (status, _) = api(&app, "DELETE", &path, bearer, None).await;
        assert_eq!(status, refused);
    }
    assert_eq!(count(&app, "SELECT count(*) FROM users").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn admins_cannot_be_removed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = bearer_for(&app, "sub-a", "a@example.com", "admin").await;
    bearer_for(&app, "sub-b", "b@example.com", "admin").await;
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT id FROM users")
        .fetch_all(&app.db)
        .await
        .unwrap();

    // Themselves and the other one.
    for id in ids {
        let (status, body) = api(&app, "DELETE", &format!("/users/{id}"), Some(&admin), None).await;
        assert_eq!(status, 403, "{body}");
    }
    assert_eq!(count(&app, "SELECT count(*) FROM users").await, 2);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn removing_an_unknown_user_is_not_found(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = bearer_for(&app, "sub-a", "a@example.com", "admin").await;
    let path = format!("/users/{}", uuid::Uuid::now_v7());

    let (status, _) = api(&app, "DELETE", &path, Some(&admin), None).await;

    assert_eq!(status, 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn any_user_lists_the_names_of_users_to_pick_from(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    // Libraries are private until their owner says otherwise.
    let zoe = bearer_for(&app, "sub-z", "z@example.com", "member").await;
    let ann = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let mut ids = Vec::new();
    // Mixed case: names sort as people read them, not by code point.
    for (bearer, name) in [(&ann, "ann"), (&admin, "Bea"), (&zoe, "Zoe")] {
        let body = Some(json!({ "display_name": name }));
        let (status, me) = api(&app, "PATCH", "/me", Some(bearer), body).await;
        assert_eq!(status, 200, "{me}");
        ids.push(me["id"].clone());
    }

    let (status, names) = api(&app, "GET", "/users/names", Some(&zoe), None).await;

    assert_eq!(status, 200);
    // The whole body: nothing but the id and the name of each.
    assert_eq!(
        names,
        json!([
            { "id": ids[0], "display_name": "ann" },
            { "id": ids[1], "display_name": "Bea" },
            { "id": ids[2], "display_name": "Zoe" },
        ])
    );
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_without_a_display_name_cannot_be_picked(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let ann = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    bearer_for(&app, "sub-new", "new@example.com", "member").await;
    let body = Some(json!({ "display_name": "Ann" }));
    let (_, me) = api(&app, "PATCH", "/me", Some(&ann), body).await;

    let (_, names) = api(&app, "GET", "/users/names", Some(&ann), None).await;

    assert_eq!(names, json!([{ "id": me["id"], "display_name": "Ann" }]));
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_names_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;

    let (status, _) = api(&app, "GET", "/users/names", None, None).await;

    assert_eq!(status, 401);
}
