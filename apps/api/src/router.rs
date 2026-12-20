use std::time::Duration;

use axum::{
    Router,
    extract::State,
    http::{HeaderName, Method, header},
    middleware::{from_fn, from_fn_with_state},
    routing::get,
};
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
    timeout::TimeoutLayer,
};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{auth, auth::Public, error::ApiError, extract::Json, middleware, state::AppState};

/// Routes that are deliberately outside the OpenAPI contract (browser
/// navigations to and from Google). The default-deny test checks them too.
pub const OUTSIDE_CONTRACT: [(&str, &str); 2] = [
    ("GET", "/auth/google/start"),
    ("GET", "/auth/google/callback"),
];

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
pub fn apply_middleware(router: Router, limits: Limits, state: &AppState) -> Router {
    router
        .layer(from_fn(middleware::require_auth_extractor))
        .layer(from_fn_with_state(state.clone(), middleware::csrf_origin))
        .layer(from_fn_with_state(
            state.clone(),
            middleware::rate_limit_auth,
        ))
        .layer(from_fn_with_state(state.clone(), middleware::rate_limit_ip))
        .layer(RequestBodyLimitLayer::new(limits.max_body_bytes))
        // One semaphore shared by every route (tower's ConcurrencyLimitLayer
        // would create one per route when applied through `Router::layer`).
        .layer(from_fn_with_state(
            Arc::new(Semaphore::new(limits.max_concurrency)),
            middleware::limit_concurrency,
        ))
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            limits.timeout,
        ))
        .layer(from_fn(middleware::catch_panic))
        .layer(from_fn(middleware::log_requests))
        .layer(from_fn(middleware::problem_json))
        .layer(from_fn(middleware::request_id))
        .layer(from_fn(middleware::security_headers))
        .layer(cors(state))
}

/// CORS for the web origin only, with credentials.
fn cors(state: &AppState) -> CorsLayer {
    let origin = state.config.web_origin.origin().ascii_serialization();
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |o, _| {
            o.as_bytes() == origin.as_bytes()
        }))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        .expose_headers([HeaderName::from_static("x-request-id")])
        .max_age(Duration::from_secs(600))
}

/// Every documented route, collected with its OpenAPI operations.
pub(crate) fn routes(doc: utoipa::openapi::OpenApi) -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(doc)
        .routes(routes!(healthz))
        .routes(routes!(auth::routes::me, crate::users::update_me))
        .routes(routes!(
            crate::invitations::create,
            crate::invitations::list
        ))
        .routes(routes!(crate::invitations::revoke))
        .routes(routes!(auth::routes::logout))
        .routes(routes!(crate::users::logout_all))
        .routes(routes!(crate::users::list_sessions))
        .routes(routes!(crate::users::revoke_session))
        .routes(routes!(
            crate::libraries::get_own,
            crate::libraries::update_own
        ))
        .routes(routes!(crate::libraries::directory))
        .routes(routes!(crate::libraries::view))
        .routes(routes!(crate::items::add, crate::items::list_own))
        .routes(routes!(crate::items::update, crate::items::remove))
        .routes(routes!(crate::tags::create_tag, crate::tags::list_tags))
        .routes(routes!(crate::tags::update_tag, crate::tags::delete_tag))
        .routes(routes!(crate::tags::apply_tag, crate::tags::detach_tag))
        .routes(routes!(
            crate::tags::suggest_tag,
            crate::tags::list_pending_suggestions
        ))
        .routes(routes!(crate::tags::list_own_suggestions))
        .routes(routes!(crate::tags::accept_suggestion))
        .routes(routes!(crate::tags::reject_suggestion))
        .routes(routes!(
            crate::readings::create_reading,
            crate::readings::list_readings
        ))
        .routes(routes!(
            crate::readings::update_reading,
            crate::readings::remove_reading
        ))
        .routes(routes!(crate::editions::create_manual))
        .routes(routes!(crate::lookup::lookup))
        .routes(routes!(crate::lookup::confirm))
        .routes(routes!(crate::editions::get, crate::editions::correct))
        .routes(routes!(auth::routes::google_mobile))
        .route("/auth/google/start", get(auth::routes::google_start))
        .route("/auth/google/callback", get(auth::routes::google_callback))
}

pub fn build_router(state: AppState) -> Router {
    let (router, _api) = crate::openapi::api_router().split_for_parts();
    let routes = router.fallback(fallback).with_state(state.clone());
    apply_middleware(routes, Limits::default(), &state)
}
