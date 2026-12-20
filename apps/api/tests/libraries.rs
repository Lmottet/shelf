//! Libraries and their visibility, over the real HTTP surface.

mod support;

use axum::{body::Body, http::Request, response::Response};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::*;

async fn call(
    app: &TestApp,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut req = Request::builder().method(method).uri(path);
    // Without a bearer token the web Origin is required (CSRF check), so a
    // missing login shows up as 401 rather than 403.
    req = match bearer {
        Some(t) => req.header("authorization", format!("Bearer {t}")),
        None => req.header("origin", WEB_ORIGIN),
    };
    let body = match body {
        Some(b) => {
            req = req.header("content-type", "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    send(app.router.clone(), req.body(body).unwrap()).await
}

async fn get_json(app: &TestApp, path: &str, bearer: &str) -> (u16, Value) {
    let res = call(app, "GET", path, Some(bearer), None).await;
    (res.status().as_u16(), json_body(res).await)
}

// ---- A Library exists from first login ------------------------------------

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_admin_has_a_private_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app.mock).await;
    let res = web_login(&app, &google, IdToken::new("sub-admin", "admin@example.com")).await;
    let cookie = cookie_pair(&res, "shelf_session").unwrap();
    let res = get_with(&app, "/me/library", ("cookie", &cookie)).await;
    assert_eq!(res.status(), 200);
    let lib = json_body(res).await;
    assert_eq!(lib["visibility"], "private");
    assert!(lib["id"].is_string() && lib["created_at"].is_string());
    assert!(lib["owner"]["id"].is_string());
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn an_invited_user_has_a_private_library_after_first_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app.mock).await;
    let admin = bearer_for(&app, "sub-admin", "admin@example.com", "admin").await;
    let res = call(
        &app,
        "POST",
        "/invitations",
        Some(&admin),
        Some(json!({ "email": "new@example.com" })),
    )
    .await;
    assert_eq!(res.status(), 201);
    let cookie = session_for(&app, &google, "sub-new", "new@example.com").await;
    let res = get_with(&app, "/me/library", ("cookie", &cookie)).await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_body(res).await["visibility"], "private");
}

#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]
async fn reading_your_library_requires_login(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = call(&app, "GET", "/me/library", None, None).await;
    assert_eq!(res.status(), 401);
}
