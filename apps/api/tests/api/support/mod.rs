use axum::{
    Router,
    body::Body,
    extract::Path,
    http::{Method, Request},
    response::Response,
};
use http_body_util::BodyExt;
use shelf_api::{
    auth::{AdminUser, AuthUser, Public},
    router::build_router,
};
use tower::ServiceExt;

mod app;
mod auth;
pub(crate) mod contract;
pub(crate) mod discord;
mod google;
mod library;
pub(crate) mod migrations;
mod steps;
pub(crate) use app::{
    TEST_SHA, TestApp, Users, unreachable_pool, unreachable_state, unreachable_state_with, users,
    users_at, users_with_env,
};
pub(crate) use auth::*;
pub(crate) use google::{CLIENT_ID, FakeGoogle, IdToken};
pub(crate) use library::{api, api_raw, author_names, refused_by, shared_edition};
pub(crate) use steps::*;

/// Router with no usable database, for DB-free routes like `/healthz`.
pub(crate) fn app() -> Router {
    build_router(unreachable_state())
}

/// Drive `app` with `req`. The answer is held to the contract here, where every
/// request passes, so no test skips it by the helper it picks.
pub(crate) async fn send(app: Router, req: Request<Body>) -> Response {
    let method = req.method().to_string();
    let path = req.uri().path().to_string();
    let (parts, body) = send_unchecked(app, req).await.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| String::from_utf8_lossy(&bytes).into())
    };
    contract::check(&method, &path, parts.status.as_u16(), &json);
    Response::from_parts(parts, Body::from(bytes))
}

/// [`send`] without the contract, for what is deliberately not in it: the
/// test-only routes, CORS preflights and requests meant to find no route.
pub(crate) async fn send_unchecked(app: Router, req: Request<Body>) -> Response {
    app.oneshot(req).await.unwrap()
}

pub(crate) async fn get(app: Router, path: &str) -> Response {
    send(app, Request::get(path).body(Body::empty()).unwrap()).await
}

/// [`get`] through [`send_unchecked`].
pub(crate) async fn get_unchecked(app: Router, path: &str) -> Response {
    send_unchecked(app, Request::get(path).body(Body::empty()).unwrap()).await
}

pub(crate) async fn json_body(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

pub(crate) async fn body_bytes(res: Response) -> Vec<u8> {
    res.into_body().collect().await.unwrap().to_bytes().to_vec()
}

use axum::routing::{get as get_route, post};
use shelf_api::{
    access::{Policy, Routes},
    router::{Limits, apply_middleware},
};
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

/// How often the handler of `/no-policy` ran. It must stay at zero.
pub(crate) static NO_POLICY_RUNS: AtomicUsize = AtomicUsize::new(0);

/// A router wrapped in the production middleware, with extra misbehaving
/// routes so limits and panic handling can be observed over HTTP.
pub(crate) fn app_with_test_routes(limits: Limits) -> Router {
    test_routes_on(unreachable_state(), limits)
}

pub(crate) fn test_routes_on(state: shelf_api::state::AppState, limits: Limits) -> Router {
    let (routes, _, policies) = Routes::new(utoipa::openapi::OpenApi::default())
        .undocumented(
            Policy::PUBLIC,
            Method::GET,
            "/boom",
            get_route(|_: Public| async { panic!("kaboom") }),
        )
        .undocumented(
            Policy::PUBLIC,
            Method::GET,
            "/boom/{said}",
            get_route(|_: Public, Path(said): Path<String>| async move {
                assert!(said.is_empty(), "no shelf named \"{said}\"");
            }),
        )
        .undocumented(
            Policy::PUBLIC,
            Method::GET,
            "/slow",
            get_route(|_: Public| async {
                tokio::time::sleep(Duration::from_millis(150)).await;
                "done"
            }),
        )
        .undocumented(
            Policy::PUBLIC,
            Method::POST,
            "/echo",
            post(|_: Public, body: axum::body::Bytes| async move { body.len().to_string() }),
        )
        .undocumented(
            Policy::ADMIN,
            Method::GET,
            "/admin-only",
            get_route(|_: AdminUser| async { "admin" }),
        )
        .undocumented(
            Policy::SIGNED_IN,
            Method::GET,
            "/member-only",
            get_route(|_: AuthUser| async { "member" }),
        )
        // Declared for any User by mistake: the handler needs an Admin.
        .undocumented(
            Policy::SIGNED_IN,
            Method::GET,
            "/wrong-admin",
            get_route(|_: AdminUser| async { "oops" }),
        )
        // Declared open by mistake: the handler needs a User.
        .undocumented(
            Policy::PUBLIC,
            Method::GET,
            "/wrong-policy",
            get_route(|_: AuthUser| async { "oops" }),
        )
        .into_parts();
    // Registered behind the back of `Routes`, so it has no policy.
    let routes = routes.route(
        "/no-policy",
        get_route(|| async {
            NO_POLICY_RUNS.fetch_add(1, Ordering::SeqCst);
        }),
    );
    apply_middleware(routes, policies, limits, state)
}
