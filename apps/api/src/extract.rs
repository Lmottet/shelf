//! `Json` and `Path` as axum has them, except that input they cannot read is
//! an [`ApiError`] that says what was wrong. Handlers use these, not axum's.

use axum::{
    extract::{
        FromRequest, FromRequestParts, OptionalFromRequest, Request,
        rejection::{JsonRejection, PathRejection},
    },
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;

use crate::error::ApiError;

#[derive(Debug)]
pub struct Json<T>(pub T);

/// JSON known to be well formed, but not yet read as any type.
type Raw = axum::Json<Box<RawValue>>;

impl<T: DeserializeOwned> Json<T> {
    /// Reading the syntax first tells "not JSON" from "JSON of the wrong
    /// shape". serde_json alone does not: it calls a number where an enum
    /// belongs a syntax error.
    fn from_raw(axum::Json(raw): Raw) -> Result<Self, ApiError> {
        match axum::Json::from_bytes(raw.get().as_bytes()) {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(misfit) => Err(ApiError::Validation(misfit.body_text())),
        }
    }
}

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Json<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        Self::from_raw(<Raw as FromRequest<S>>::from_request(req, state).await?)
    }
}

/// `Option<Json<T>>`: `None` when the request has no body.
impl<T: DeserializeOwned, S: Send + Sync> OptionalFromRequest<S> for Json<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Option<Self>, ApiError> {
        let raw = <Raw as OptionalFromRequest<S>>::from_request(req, state).await?;
        raw.map(Self::from_raw).transpose()
    }
}

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

#[derive(Debug)]
pub struct Path<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for Path<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let axum::extract::Path(value) =
            axum::extract::Path::<T>::from_request_parts(parts, state).await?;
        Ok(Self(value))
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        let code = match &rejection {
            JsonRejection::JsonSyntaxError(_) => "malformed_json",
            JsonRejection::MissingJsonContentType(_) => "unsupported_media_type",
            other if other.status() == StatusCode::PAYLOAD_TOO_LARGE => "payload_too_large",
            _ => "bad_request",
        };
        ApiError::Unreadable {
            status: rejection.status(),
            code,
            detail: rejection.body_text(),
        }
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        if rejection.status().is_server_error() {
            return ApiError::Internal(rejection.body_text());
        }
        ApiError::Unreadable {
            status: rejection.status(),
            code: "bad_request",
            detail: rejection.body_text(),
        }
    }
}
