//! OpenAPI document, generated from the handlers' `#[utoipa::path]` attributes.
//! Building it needs no DB and no network.

use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

use crate::{router, state::AppState};

/// RFC 9457 problem+json body returned for every error.
#[derive(Serialize, ToSchema)]
pub struct Problem {
    /// Stable URN identifying the problem type.
    #[serde(rename = "type")]
    pub type_: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    /// Stable machine-readable error code.
    pub code: String,
    /// Matches the `x-request-id` response header.
    pub request_id: String,
}

#[derive(OpenApi)]
#[openapi(
    info(title = "shelf API", version = "0.1.0"),
    components(schemas(Problem))
)]
struct ApiDoc;

/// The full OpenAPI document.
pub fn spec() -> utoipa::openapi::OpenApi {
    let (_router, api) = router::routes(ApiDoc::openapi()).split_for_parts();
    api
}

/// Router plus document in one go; used by `build_router`.
pub fn api_router() -> utoipa_axum::router::OpenApiRouter<AppState> {
    router::routes(ApiDoc::openapi())
}
