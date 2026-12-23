//! Helpers for Editions and Library Items tests.

use axum::{body::Body, http::Request, response::Response};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::{TestApp, WEB_ORIGIN, json_body, send};

/// Call the API; without a bearer the web Origin is sent so a missing login
/// shows up as 401 rather than a CSRF 403.
pub(crate) async fn api(
    app: &TestApp,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let res = api_raw(app, method, path, bearer, body).await;
    let status = res.status().as_u16();
    let body = if status == 204 {
        Value::Null
    } else {
        json_body(res).await
    };
    super::contract::check(method, path, status, &body);
    (status, body)
}

pub(crate) async fn api_raw(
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
pub(crate) async fn shared_edition(pool: &PgPool, isbn13: &str, title: &str) -> Uuid {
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

/// The names of an Edition answer's Authors, in order.
pub(crate) fn author_names(edition: &Value) -> Value {
    let authors = edition["authors"]
        .as_array()
        .expect("an Edition lists authors");
    authors.iter().map(|a| a["name"].clone()).collect()
}

/// What the previous release reads as an Edition's authors.
pub(crate) async fn mirrored_authors(pool: &PgPool, edition: Uuid) -> Vec<String> {
    sqlx::query_scalar("SELECT authors FROM editions WHERE id = $1")
        .bind(edition)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The name of the constraint that refuses `sql` with `value` bound as `$1`,
/// for writes the app's own checks would never let through.
pub(crate) async fn refused_by(pool: &PgPool, sql: &'static str, value: &str) -> Option<String> {
    let error = sqlx::query(sql).bind(value).execute(pool).await.err()?;
    Some(error.as_database_error()?.constraint()?.to_string())
}
