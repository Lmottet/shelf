use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    middleware::{from_fn, from_fn_with_state},
};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{auth::Public, error::ApiError, middleware, state::AppState};

#[derive(Serialize, ToSchema)]
struct Health {
    status: &'static str,
    sha: String,
}

/// Liveness probe.
///
/// DB-free: never touches Postgres. Reports the commit SHA this build was made from.
#[utoipa::path(
    get,
    path = "/healthz",
    tag = "ops",
    responses(
        (status = 200, description = "The API is up", body = Health),
        (status = 500, description = "Unexpected failure", body = crate::openapi::Problem, content_type = "application/problem+json"),
    )
)]
async fn healthz(_: Public, State(state): State<AppState>) -> Json<Health> {
    Json(Health {
        status: "ok",
        sha: state.sha,
    })
}

async fn fallback() -> ApiError {
    ApiError::NotFound
}

/// Request limits applied to every route.
#[derive(Debug, Clone)]
pub struct Limits {
    pub max_body_bytes: usize,
    pub timeout: Duration,
    pub max_concurrency: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_body_bytes: 1024 * 1024,
            timeout: Duration::from_secs(15),
            max_concurrency: 64,
        }
    }
}

/// Wrap routes in the shared layers. Later `.layer` calls are outer.
pub fn apply_middleware(router: Router, limits: Limits) -> Router {
    router
        .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            limits.timeout,
        ))
        // One semaphore shared by every route (tower's ConcurrencyLimitLayer
        // would create one per route when applied through `Router::layer`).
        .layer(from_fn_with_state(
            Arc::new(Semaphore::new(limits.max_concurrency)),
            middleware::limit_concurrency,
        ))
        .layer(from_fn(middleware::catch_panic))
        .layer(from_fn(middleware::log_requests))
        .layer(from_fn(middleware::problem_json))
        .layer(from_fn(middleware::request_id))
        .layer(from_fn(middleware::security_headers))
}

/// Every documented route, collected with its OpenAPI operations.
pub(crate) fn routes(doc: utoipa::openapi::OpenApi) -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(doc).routes(routes!(healthz))
}

pub fn build_router(state: AppState) -> Router {
    let (router, _api) = crate::openapi::api_router().split_for_parts();
    let routes = router.fallback(fallback).with_state(state);
    apply_middleware(routes, Limits::default())
}
