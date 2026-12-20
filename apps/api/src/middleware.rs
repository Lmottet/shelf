//! Cross-cutting layers: request IDs, problem+json normalisation, logging,
//! panic catching and security headers.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use tokio::sync::Semaphore;

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use futures_util::FutureExt;

use crate::{
    error::{ApiError, REQUEST_ID, problem_for_status},
    state::AppState,
};

const REQUEST_ID_HEADER: &str = "x-request-id";

fn is_acceptable_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Generate or propagate `x-request-id`, make it available to error bodies
/// and echo it on the response.
pub async fn request_id(req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|s| is_acceptable_id(s))
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
    let mut res = REQUEST_ID.scope(id.clone(), next.run(req)).await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut()
            .insert(HeaderName::from_static(REQUEST_ID_HEADER), v);
    }
    res
}

/// Turn any bare 4xx/5xx (router 404/405, body limit, timeout...) into problem+json.
pub async fn problem_json(req: Request, next: Next) -> Response {
    let res = next.run(req).await;
    let status = res.status();
    let is_problem = res
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    if (status.is_client_error() || status.is_server_error()) && !is_problem {
        return problem_for_status(status);
    }
    res
}

/// One log line per request: method, matched route, status, latency.
/// No PII. `/healthz` is excluded.
pub async fn log_requests(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "unmatched".to_string(), |p| p.as_str().to_string());
    let start = Instant::now();
    let res = next.run(req).await;
    if route != "/healthz" {
        let request_id = REQUEST_ID.try_with(Clone::clone).unwrap_or_default();
        tracing::info!(
            %method,
            route,
            status = res.status().as_u16(),
            latency_ms = start.elapsed().as_millis() as u64,
            request_id,
            "request"
        );
    }
    res
}

/// Map a panic in any inner layer or handler to the generic 500.
pub async fn catch_panic(req: Request, next: Next) -> Response {
    match std::panic::AssertUnwindSafe(next.run(req))
        .catch_unwind()
        .await
    {
        Ok(res) => res,
        Err(payload) => {
            let msg = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "non-string panic payload".to_string());
            ApiError::Internal(format!("panic: {msg}")).into_response()
        }
    }
}

/// Security headers on every response. `Cache-Control` is only defaulted, so
/// public endpoints may override it.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'",
        ),
        ("strict-transport-security", "max-age=31536000"),
    ] {
        h.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    h.entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    res
}

/// Cap in-flight requests; excess requests queue. The timeout layer sits
/// outside this one, so queueing counts against it. `/healthz` never queues:
/// a busy app must not look dead.
pub async fn limit_concurrency(
    State(permits): State<Arc<Semaphore>>,
    req: Request,
    next: Next,
) -> Response {
    if req.uri().path() == "/healthz" {
        return next.run(req).await;
    }
    let _permit = permits.acquire().await;
    next.run(req).await
}

/// Set by `Public`, `AuthUser` and `AdminUser` when a handler runs.
#[derive(Clone, Debug, Default)]
pub struct AuthMarker(Arc<AtomicBool>);

impl AuthMarker {
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Attached to the 500 produced for a handler that ran with no auth extractor.
#[derive(Clone, Copy, Debug)]
pub struct MissingAuthExtractor;

/// Default deny: a matched route whose handler never took `Public`,
/// `AuthUser` or `AdminUser` is answered with a generic 500 and logged.
/// (405 is the method router's own fallback, not a handler.)
pub async fn require_auth_extractor(mut req: Request, next: Next) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_string());
    let marker = AuthMarker::default();
    req.extensions_mut().insert(marker.clone());
    let res = next.run(req).await;
    match route {
        Some(route)
            if !marker.0.load(Ordering::SeqCst)
                && res.status() != axum::http::StatusCode::METHOD_NOT_ALLOWED =>
        {
            tracing::error!(route, "handler ran without an auth extractor");
            let mut res =
                ApiError::Internal(format!("route {route} has no auth extractor")).into_response();
            res.extensions_mut().insert(MissingAuthExtractor);
            res
        }
        _ => res,
    }
}

/// CSRF: an unsafe method must carry the web `Origin`, unless it authenticates
/// with a bearer token (no ambient credentials, so there is nothing to forge).
pub async fn csrf_origin(State(state): State<AppState>, req: Request, next: Next) -> Response {
    use axum::http::Method;
    let safe = matches!(
        *req.method(),
        Method::GET | Method::HEAD | Method::OPTIONS | Method::TRACE
    );
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("Bearer "));
    // The mobile exchange has no Origin and no bearer yet: it authenticates
    // with the ID token itself and sets no cookie, so there is nothing to forge.
    let exempt = bearer || req.uri().path() == "/auth/google/mobile";
    if !safe && !exempt {
        let expected = state.config.web_origin.origin().ascii_serialization();
        let ok = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|o| o == expected);
        if !ok {
            tracing::warn!("unsafe request without the web origin");
            return ApiError::Forbidden.into_response();
        }
    }
    next.run(req).await
}

/// Per-IP limit on `/auth/*` only.
pub async fn rate_limit_auth(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if req.uri().path().starts_with("/auth/") {
        let ip = crate::auth::ratelimit::client_ip(&req);
        if let Err(wait) = state.auth_limiter.check(&ip) {
            return ApiError::RateLimited {
                retry_after_secs: wait.as_secs().max(1),
            }
            .into_response();
        }
    }
    next.run(req).await
}

/// Global per-IP limit on every route except the `/healthz` keep-alive probe.
pub async fn rate_limit_ip(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if req.uri().path() != "/healthz" {
        let ip = crate::auth::ratelimit::client_ip(&req);
        if let Err(wait) = state.ip_limiter.check(&ip) {
            return ApiError::RateLimited {
                retry_after_secs: wait.as_secs().max(1),
            }
            .into_response();
        }
    }
    next.run(req).await
}
