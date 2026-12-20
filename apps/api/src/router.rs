use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer};

use crate::{auth::Public, error::ApiError, middleware, state::AppState};

#[derive(Serialize)]
struct Health {
    status: &'static str,
    sha: String,
}

/// DB-free liveness probe. Must never touch Postgres.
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

pub fn build_router(state: AppState) -> Router {
    let routes = Router::new()
        .route("/healthz", get(healthz))
        .fallback(fallback)
        .with_state(state);
    apply_middleware(routes, Limits::default())
}
