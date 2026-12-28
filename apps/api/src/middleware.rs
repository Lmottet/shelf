//! Cross-cutting layers: request IDs, problem+json normalisation, logging,
//! panic catching and security headers.

use std::{
    panic::{AssertUnwindSafe, resume_unwind},
    sync::Arc,
    time::Instant,
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use futures_util::FutureExt;
use tokio::sync::Semaphore;
use tracing::Instrument;

use crate::{
    access::policy_of,
    auth::bearer_token,
    error::{ApiError, REQUEST_ID, problem_for_status},
    ratelimit::client_ip,
    state::AppState,
};

const REQUEST_ID_HEADER: &str = "x-request-id";

fn is_acceptable_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Generate or propagate `x-request-id`, make it available to error bodies,
/// echo it on the response, and open the request's span: every log line
/// written while handling it (the access line, a 500's cause) carries it.
/// `user_id` starts empty, which writes nothing: `access::enforce` records it
/// once it has authenticated the caller.
pub(crate) async fn request_id(req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|s| is_acceptable_id(s))
        .map_or_else(|| uuid::Uuid::now_v7().to_string(), str::to_owned);
    // The template, never the path: it says which handler, and holds no value.
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str);
    let span = tracing::info_span!(
        "request",
        request_id = %id,
        route,
        method = %req.method(),
        user_id = tracing::field::Empty
    );
    let mut res = REQUEST_ID
        .scope(id.clone(), next.run(req))
        .instrument(span)
        .await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut()
            .insert(HeaderName::from_static(REQUEST_ID_HEADER), v);
    }
    res
}

/// Turn any bare 4xx/5xx (router 404/405, body limit, timeout...) into
/// problem+json. A bare 5xx comes from no handler, so it is logged here.
pub(crate) async fn problem_json(req: Request, next: Next) -> Response {
    let res = next.run(req).await;
    let status = res.status();
    let is_problem = res
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    if status.is_server_error() && !is_problem {
        tracing::error!(
            status = status.as_u16(),
            error_kind = status.as_u16(),
            "a request failed outside its handler"
        );
    }
    if (status.is_client_error() || status.is_server_error()) && !is_problem {
        return problem_for_status(status);
    }
    res
}

/// One log line per request: method, matched route, status, latency.
/// No PII. The health probes are excluded: monitors call them all day.
pub(crate) async fn log_requests(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "unmatched".to_string(), |p| p.as_str().to_string());
    let start = Instant::now();
    let res = next.run(req).await;
    if !matches!(route.as_str(), "/healthz" | "/healthz/bot") {
        tracing::info!(
            %method,
            route,
            status = res.status().as_u16(),
            latency_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
            "request"
        );
    }
    res
}

/// What a caught panic said.
pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload")
}

/// Run a task so that its panic is logged at once, under the task's name, then
/// passed on: nobody may ever join it.
pub async fn logging_panic<T>(task: &'static str, work: impl Future<Output = T>) -> T {
    match AssertUnwindSafe(work).catch_unwind().await {
        Ok(done) => done,
        Err(payload) => {
            let panic = panic_message(payload.as_ref());
            // The task is in the kind: different tasks are different bugs.
            tracing::error!(task, panic, error_kind = %format_args!("panic:{task}"), "a task panicked");
            resume_unwind(payload)
        }
    }
}

/// For tower-http's `CatchPanicLayer`: a panic in any inner layer or handler
/// becomes the generic 500, its message logged.
#[allow(
    clippy::needless_pass_by_value,
    reason = "CatchPanicLayer calls it with an owned payload"
)]
pub(crate) fn panic_response(payload: Box<dyn std::any::Any + Send>) -> Response {
    let panic = panic_message(payload.as_ref());
    tracing::error!(panic, error_kind = "panic", "a request handler panicked");
    problem_for_status(StatusCode::INTERNAL_SERVER_ERROR)
}

/// Security headers on every response. `Cache-Control` is only defaulted, so
/// public endpoints may override it.
pub(crate) async fn security_headers(req: Request, next: Next) -> Response {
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
/// outside this one, so queueing counts against it. The health probe never
/// queues: a busy app must not look dead.
pub(crate) async fn limit_concurrency(
    State(permits): State<Arc<Semaphore>>,
    req: Request,
    next: Next,
) -> Response {
    if policy_of(&req).is_some_and(|p| !p.limited) {
        return next.run(req).await;
    }
    // Nothing closes the semaphore: an error here is a bug, not a full house.
    let Ok(_permit) = permits.acquire().await else {
        return ApiError::from(anyhow::anyhow!("concurrency semaphore closed")).into_response();
    };
    next.run(req).await
}

/// CSRF: an unsafe method must carry the web `Origin`, unless it authenticates
/// with a bearer token (no ambient credentials, so there is nothing to forge).
pub(crate) async fn csrf_origin(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let bearer = bearer_token(req.headers()).is_some();
    let checked = policy_of(&req).is_none_or(|p| p.origin_checked);
    if checked && !bearer && !req.method().is_safe() {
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

/// Per-IP limits: the stricter one on signing in and out, and the global one.
pub(crate) async fn rate_limit(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let policy = policy_of(&req);
    if policy.is_none_or(|p| p.limited) {
        let ip = client_ip(&req);
        let mut allowed = state.ip_limiter.check(&ip);
        if allowed.is_ok() && policy.is_some_and(|p| p.auth_limited) {
            allowed = state.auth_limiter.check(&ip);
        }
        if let Err(refusal) = allowed {
            return refusal.into_response();
        }
    }
    next.run(req).await
}
