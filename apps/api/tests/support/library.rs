//! Helpers for Editions and Library Items tests.

use axum::{body::Body, http::Request, response::Response};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::{TestApp, WEB_ORIGIN, json_body, send};

/// Call the API; without a bearer the web Origin is sent so a missing login
/// shows up as 401 rather than a CSRF 403.
pub async fn api(
    app: &TestApp,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let res = api_raw(app, method, path, bearer, body).await;
    let status = res.status().as_u16();
    if status == 204 {
        return (status, Value::Null);
    }
    (status, json_body(res).await)
}

pub async fn api_raw(
    app: &TestApp,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut req = Request::builder().method(method).uri(path);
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

/// A shared Edition as the ISBN lookup ticket will create them. Tests insert
/// it directly because no endpoint creates shared Editions yet.
pub async fn shared_edition(pool: &PgPool, isbn13: &str, title: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO editions (id, title, authors, format, isbn13, source, fetched_at, created_at)
         VALUES ($1, $2, ARRAY['Some Author'], 'physical', $3, 'open_library', now(), now())",
    )
    .bind(id)
    .bind(title)
    .bind(isbn13)
    .execute(pool)
    .await
    .unwrap();
    id
}
