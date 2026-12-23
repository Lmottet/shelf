//! OpenAPI document, generated from the handlers' `#[utoipa::path]` attributes.
//! Building it needs no DB and no network.

use utoipa::OpenApi;

use crate::error::Problem;

#[derive(OpenApi)]
#[openapi(
    info(title = "shelf API", version = env!("CARGO_PKG_VERSION")),
    components(schemas(Problem)),
    modifiers(&SecuritySchemes)
)]
pub(crate) struct ApiDoc;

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
    let (_router, doc, _policies) = crate::router::routes().into_parts();
    doc
}
