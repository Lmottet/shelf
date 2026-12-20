#![allow(dead_code, unused_imports)] // shared by several test files; each uses a subset

use axum::{Router, body::Body, http::Request, response::Response};
use http_body_util::BodyExt;
use shelf_api::{
    auth::{AdminUser, AuthUser, Public},
    router::build_router,
};
use tower::ServiceExt;

mod app;
mod auth;
mod google;
mod library;
pub use app::{TEST_SHA, TestApp, test_config, unreachable_pool, unreachable_state};
pub use auth::*;
pub use google::{CLIENT_ID, FakeGoogle, IdToken};
pub use library::{api, api_raw, shared_edition};

/// Router with no usable database, for DB-free routes like `/healthz`.
pub fn app() -> Router {
    build_router(unreachable_state())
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

pub async fn body_bytes(res: Response) -> Vec<u8> {
    res.into_body().collect().await.unwrap().to_bytes().to_vec()
}

use axum::routing::{get as get_route, post};
use shelf_api::router::{Limits, apply_middleware};
use std::time::Duration;

/// A router wrapped in the production middleware, with extra misbehaving
/// routes so limits and panic handling can be observed over HTTP.
pub fn app_with_test_routes(limits: Limits) -> Router {
    test_routes_on(unreachable_state(), limits)
}

pub fn test_routes_on(state: shelf_api::state::AppState, limits: Limits) -> Router {
    let routes = Router::new()
        .route("/boom", get_route(|_: Public| async { panic!("kaboom") }))
        .route(
            "/slow",
            get_route(|_: Public| async {
                tokio::time::sleep(Duration::from_millis(150)).await;
                "done"
            }),
        )
        .route(
            "/echo",
            post(|_: Public, body: axum::body::Bytes| async move { body.len().to_string() }),
        )
        .route("/admin-only", get_route(|_: AdminUser| async { "admin" }))
        .route("/member-only", get_route(|_: AuthUser| async { "member" }))
        // Deliberately forgets its auth extractor.
        .route("/forgot-auth", get_route(|| async { "oops" }))
        .with_state(state.clone());
    apply_middleware(routes, limits, &state)
}
