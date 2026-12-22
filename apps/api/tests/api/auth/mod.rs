//! Sign-in and the access policies, all over the real HTTP surface against a
//! fake Google. Sessions are in `sessions.rs`.

mod access;
mod mobile;
mod web;

use std::time::{Duration, Instant};

use crate::support::*;
use axum::{body::Body, http::Request};
use serde_json::{Value, json};
use sqlx::PgPool;
use wiremock::{Mock, ResponseTemplate};

pub(crate) const ADMIN_EMAIL: &str = "admin@example.com";

const MOBILE_AUD: &str = "test-mobile-aud";

pub(crate) async fn setup(pool: PgPool) -> (TestApp, FakeGoogle) {
    let app = TestApp::new(pool).await;
    let google = FakeGoogle::mount(&app).await;
    (app, google)
}

pub(crate) async fn count(app: &TestApp, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(&app.db)
        .await
        .unwrap()
}

fn assert_signed_in(res: &axum::response::Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/");
    assert!(
        cookie_pair(res, "shelf_session").is_some(),
        "no session cookie"
    );
}

fn assert_refused(res: &axum::response::Response) {
    assert_eq!(res.status(), 303);
    assert_eq!(location(res), "http://localhost:5173/login?error=1");
    assert!(
        cookie_pair(res, "shelf_session").is_none(),
        "session issued"
    );
}

/// Everything a client can observe about a failure, minus per-request noise.
async fn describe(res: axum::response::Response) -> (u16, Vec<(String, String)>, Vec<u8>) {
    let status = res.status().as_u16();
    let mut headers: Vec<(String, String)> = res
        .headers()
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "date" | "x-request-id"))
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string()))
        .collect();
    headers.sort();
    (status, headers, body_bytes(res).await)
}

async fn mobile(app: &TestApp, body: Value) -> axum::response::Response {
    // No Origin header: a native app has none.
    send(
        app.router.clone(),
        Request::post("/auth/google/mobile")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
    )
    .await
}
