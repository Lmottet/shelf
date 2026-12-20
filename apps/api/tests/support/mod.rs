#![allow(dead_code)] // shared by several test files; each uses a subset

use axum::{Router, body::Body, http::Request, response::Response};
use http_body_util::BodyExt;
use shelf_api::{router::build_router, state::AppState};
use tower::ServiceExt;

mod app;
pub use app::{TEST_SHA, TestApp, test_config, unreachable_pool};

/// Router with no usable database, for DB-free routes like `/healthz`.
pub fn app() -> Router {
    build_router(AppState::new(
        TEST_SHA.to_string(),
        unreachable_pool(),
        shelf_api::clock::Clock::real(),
    ))
}

pub async fn send(app: Router, req: Request<Body>) -> Response {
    app.oneshot(req).await.unwrap()
}

pub async fn get(app: Router, path: &str) -> Response {
    send(app, Request::get(path).body(Body::empty()).unwrap()).await
}

pub async fn json_body(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

use axum::routing::{get as get_route, post};
use shelf_api::router::{Limits, apply_middleware};
use std::time::Duration;

/// A router wrapped in the production middleware, with extra misbehaving
/// routes so limits and panic handling can be observed over HTTP.
pub fn app_with_test_routes(limits: Limits) -> Router {
    let routes = Router::new()
        .route("/boom", get_route(|| async { panic!("kaboom") }))
        .route(
            "/slow",
            get_route(|| async {
                tokio::time::sleep(Duration::from_millis(150)).await;
                "done"
            }),
        )
        .route(
            "/echo",
            post(|body: axum::body::Bytes| async move { body.len().to_string() }),
        );
    apply_middleware(routes, limits)
}
