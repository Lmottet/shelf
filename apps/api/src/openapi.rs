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
    components(schemas(Problem)),
    modifiers(&SecuritySchemes)
)]
struct ApiDoc;

/// Registers the two ways to present a Session: bearer token or cookie.
struct SecuritySchemes;

impl utoipa::Modify for SecuritySchemes {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        use utoipa::openapi::security::{
            ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme,
        };
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
        components.add_security_scheme(
            "cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(
                crate::auth::SESSION_COOKIE,
            ))),
        );
    }
}

/// The full OpenAPI document.
pub fn spec() -> utoipa::openapi::OpenApi {
    let (_router, api) = router::routes(ApiDoc::openapi()).split_for_parts();
    api
}

/// Router plus document in one go; used by `build_router`.
pub fn api_router() -> utoipa_axum::router::OpenApiRouter<AppState> {
    router::routes(ApiDoc::openapi())
}
