use std::convert::Infallible;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

/// Explicit marker for a route that needs no authentication.
///
/// Handlers may only take `AuthUser`, `AdminUser` or `Public`; taking `Public`
/// is the visible, reviewable way to say "this route is open".
#[derive(Debug, Clone, Copy)]
pub struct Public;

impl<S: Send + Sync> FromRequestParts<S> for Public {
    type Rejection = Infallible;

    async fn from_request_parts(_: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Public)
    }
}
