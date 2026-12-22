//! One error type for every handler, rendered as RFC 9457 problem+json.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

tokio::task_local! {
    /// Request ID of the request currently being handled (set by middleware).
    pub static REQUEST_ID: String;
}

fn current_request_id() -> String {
    REQUEST_ID
        .try_with(Clone::clone)
        .unwrap_or_else(|_| "unknown".to_string())
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("validation failed: {0}")]
    Validation(String),
    /// The body or path could not be read at all (see `extract`).
    #[error("unreadable request: {detail}")]
    Unreadable {
        status: StatusCode,
        code: &'static str,
        detail: String,
    },
    #[error("authentication required")]
    Unauthenticated,
    #[error("forbidden")]
    Forbidden,
    /// Also used for another User's private Library.
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("rate limited")]
    RateLimited { retry_after_secs: u64 },
    #[error("upstream failure: {0}")]
    Upstream(String),
    /// The whole chain of causes is logged; the client only ever sees a
    /// generic body.
    #[error("internal error: {0:#}")]
    Internal(anyhow::Error),
}

/// A failed query is a bug in our SQL or an outage: a 500. A constraint a
/// User can run into is mapped where the statement is written, with
/// [`taken`].
impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::Internal(anyhow::Error::new(e).context("database"))
    }
}

/// For `.map_err` on a statement that can break the unique `constraint`: a
/// 409 saying `detail`, and any other failure as usual.
pub(crate) fn taken(
    constraint: &'static str,
    detail: &'static str,
) -> impl Fn(sqlx::Error) -> ApiError {
    move |e| {
        let broken = e.as_database_error().and_then(|d| d.constraint());
        if broken == Some(constraint) {
            ApiError::Conflict(detail.to_string())
        } else {
            e.into()
        }
    }
}

/// RFC 9457 problem+json body returned for every error.
#[derive(Serialize, ToSchema)]
pub(crate) struct Problem {
    /// Stable URN identifying the problem type.
    #[serde(rename = "type")]
    type_: String,
    title: String,
    status: u16,
    detail: String,
    /// Stable machine-readable error code.
    code: String,
    /// Matches the `x-request-id` response header.
    request_id: String,
}

pub(crate) fn problem_response(
    status: StatusCode,
    code: &str,
    title: &str,
    detail: &str,
) -> Response {
    let body = Problem {
        type_: format!("urn:shelf:problem:{code}"),
        title: title.to_string(),
        status: status.as_u16(),
        detail: detail.to_string(),
        code: code.to_string(),
        request_id: current_request_id(),
    };
    let mut res = (status, Json(body)).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    res
}

/// Generic problem for a bare status produced outside our handlers
/// (router 404/405, body-limit 413, timeout 503, ...).
pub(crate) fn problem_for_status(status: StatusCode) -> Response {
    let (code, detail) = match status {
        StatusCode::NOT_FOUND => ("not_found", "The requested resource was not found."),
        StatusCode::METHOD_NOT_ALLOWED => (
            "method_not_allowed",
            "This method is not allowed for the resource.",
        ),
        StatusCode::SERVICE_UNAVAILABLE => ("timeout", "The request took too long to complete."),
        StatusCode::PAYLOAD_TOO_LARGE => ("payload_too_large", "The request body is too large."),
        StatusCode::TOO_MANY_REQUESTS => ("rate_limited", "Too many requests."),
        s if s.is_server_error() => ("internal", "An internal error occurred."),
        _ => ("bad_request", "The request could not be processed."),
    };
    let title = status.canonical_reason().unwrap_or("Error");
    problem_response(status, code, title, detail)
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match &self {
            ApiError::Validation(d) => problem_response(
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
                "Validation failed",
                d,
            ),
            ApiError::Unreadable {
                status,
                code,
                detail,
            } => {
                let title = status.canonical_reason().unwrap_or("Error");
                problem_response(*status, code, title, detail)
            }
            ApiError::Unauthenticated => problem_response(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Unauthenticated",
                "Authentication is required.",
            ),
            ApiError::Forbidden => problem_response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Forbidden",
                "You are not allowed to do this.",
            ),
            ApiError::NotFound => problem_for_status(StatusCode::NOT_FOUND),
            ApiError::Conflict(d) => {
                problem_response(StatusCode::CONFLICT, "conflict", "Conflict", d)
            }
            ApiError::RateLimited { retry_after_secs } => {
                let mut res = problem_for_status(StatusCode::TOO_MANY_REQUESTS);
                res.headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from(*retry_after_secs));
                res
            }
            ApiError::Upstream(_) => {
                tracing::error!(error = %self, "upstream failure");
                problem_response(
                    StatusCode::BAD_GATEWAY,
                    "upstream",
                    "Bad Gateway",
                    "An upstream service failed.",
                )
            }
            ApiError::Internal(_) => {
                tracing::error!(error = %self, "internal error");
                problem_for_status(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}
