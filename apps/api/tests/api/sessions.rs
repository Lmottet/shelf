//! Listing and revoking Sessions, logging out everywhere, and the rename
//! freeing the old display name, over the real HTTP surface.

use crate::support::*;
use axum::{body::Body, http::Request, response::Response};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn call(app: &TestApp, method: &str, path: &str, bearer: Option<&str>) -> Response {
    let mut req = Request::builder().method(method).uri(path);
    // Without a bearer token the web Origin is required (CSRF check), so a
    // missing login shows up as 401 rather than 403.
    req = match bearer {
        Some(t) => req.header("authorization", format!("Bearer {t}")),
        None => req.header("origin", WEB_ORIGIN),
    };
    send(app.router.clone(), req.body(Body::empty()).unwrap()).await
}

async fn status_of(app: &TestApp, bearer: &str) -> u16 {
    call(app, "GET", "/me", Some(bearer))
        .await
        .status()
        .as_u16()
}

/// A second Session for the User behind `bearer`.
async fn extra_session(app: &TestApp, email: &str) -> String {
    let id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(&app.db)
        .await
        .unwrap();
    shelf_api::auth::sessions::create(&app.state, id.into(), shelf_api::auth::sessions::Kind::Web)
        .await
        .unwrap()
        .token
}

async fn sessions(app: &TestApp, bearer: &str) -> Vec<Value> {
    let res = call(app, "GET", "/me/sessions", Some(bearer)).await;
    assert_eq!(res.status(), 200);
    json_body(res).await.as_array().unwrap().clone()
}

// ---- GET /me/sessions ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn a_user_lists_their_own_sessions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let _a2 = extra_session(&app, "a@example.com").await;
    let _b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let list = sessions(&app, &a).await;
    assert_eq!(list.len(), 2);
    assert_eq!(list.iter().filter(|s| s["current"] == true).count(), 1);
    let kinds: Vec<&str> = list.iter().map(|s| s["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"mobile") && kinds.contains(&"web"));
    for s in &list {
        assert!(
            s["id"].is_string() && s["created_at"].is_string() && s["last_used_at"].is_string()
        );
        // Never any token material.
        let keys: Vec<&String> = s.as_object().unwrap().keys().collect();
        assert!(
            keys.iter()
                .all(|k| !k.contains("token") && !k.contains("hash")),
            "{keys:?}"
        );
    }
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn listing_sessions_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(call(&app, "GET", "/me/sessions", None).await.status(), 401);
}

// ---- DELETE /me/sessions/{id} --------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_a_session_ends_it_and_leaves_the_others(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let a2 = extra_session(&app, "a@example.com").await;
    let a3 = extra_session(&app, "a@example.com").await;
    let other = sessions(&app, &a2)
        .await
        .into_iter()
        .find(|s| s["current"] == true)
        .unwrap();
    let path = format!("/me/sessions/{}", other["id"].as_str().unwrap());
    assert_eq!(call(&app, "DELETE", &path, Some(&a)).await.status(), 204);
    assert_eq!(status_of(&app, &a2).await, 401);
    assert_eq!(status_of(&app, &a).await, 200);
    assert_eq!(status_of(&app, &a3).await, 200);
    // Already gone.
    assert_eq!(call(&app, "DELETE", &path, Some(&a)).await.status(), 404);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn revoking_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let path = format!("/me/sessions/{}", uuid::Uuid::now_v7());
    assert_eq!(call(&app, "DELETE", &path, None).await.status(), 401);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn another_users_session_is_not_found_and_untouched(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let a_id = sessions(&app, &a).await[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/me/sessions/{a_id}");
    let res = call(&app, "DELETE", &path, Some(&b)).await;
    assert_eq!(res.status(), 404);
    assert_eq!(status_of(&app, &a).await, 200);
    assert_eq!(status_of(&app, &b).await, 200);
}

// ---- POST /auth/logout-all -----------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logging_out_everywhere_deletes_all_of_the_users_sessions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let a2 = extra_session(&app, "a@example.com").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let res = call(&app, "POST", "/auth/logout-all", Some(&a)).await;
    assert_eq!(res.status(), 204);
    assert_eq!(status_of(&app, &a).await, 401);
    assert_eq!(status_of(&app, &a2).await, 401);
    assert_eq!(status_of(&app, &b).await, 200);
    assert_eq!(sessions(&app, &b).await.len(), 1);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn logging_out_everywhere_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    assert_eq!(
        call(&app, "POST", "/auth/logout-all", None).await.status(),
        401
    );
    assert_eq!(status_of(&app, &b).await, 200);
}

// ---- PATCH /me: the old name is freed --------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn renaming_frees_the_old_name(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let b = bearer_for(&app, "sub-b", "b@example.com", "member").await;
    let rename = |t: &str, n: &str| {
        let req = Request::builder()
            .method("PATCH")
            .uri("/me")
            .header("authorization", format!("Bearer {t}"))
            .header("content-type", "application/json")
            .body(Body::from(json!({ "display_name": n }).to_string()))
            .unwrap();
        send(app.router.clone(), req)
    };
    assert_eq!(rename(&a, "Mia").await.status(), 200);
    assert_eq!(rename(&b, "mia").await.status(), 409);
    assert_eq!(rename(&a, "Zoe").await.status(), 200);
    assert_eq!(rename(&b, "mia").await.status(), 200);
}

// ---- last use and expiry ----------------------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn last_use_is_recorded_at_most_once_an_hour(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    let last_used = async || sessions(&app, &a).await[0]["last_used_at"].clone();
    let at_sign_in = last_used().await;

    app.clock.advance(time::Duration::minutes(50));
    assert_eq!(last_used().await, at_sign_in);
    app.clock.advance(time::Duration::minutes(20));
    assert_ne!(last_used().await, at_sign_in);
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn expired_sessions_are_not_listed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let a = bearer_for(&app, "sub-a", "a@example.com", "member").await;
    app.clock.advance(time::Duration::days(20));
    let idle = extra_session(&app, "a@example.com").await;
    assert_eq!(sessions(&app, &a).await.len(), 2);

    app.clock.advance(time::Duration::days(20));
    assert_eq!(status_of(&app, &a).await, 200);
    app.clock.advance(time::Duration::days(15)); // `idle` is 35 days unused
    assert_eq!(sessions(&app, &a).await.len(), 1);
    assert_eq!(status_of(&app, &idle).await, 401);
}
