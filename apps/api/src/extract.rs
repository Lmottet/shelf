//! `Json`, `Path` and `Query` as axum has them, except that input they cannot read is
//! an [`ApiError`] that says what was wrong. Handlers use these, not axum's.

use axum::{
    extract::{
        FromRequest, FromRequestParts, OptionalFromRequest, Request,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;

use crate::error::{ApiError, ProblemCode};

/// Postgres text cannot hold a NUL, so none gets in: a 422 whatever the field.
fn nul() -> ApiError {
    ApiError::Validation("text must not contain NUL characters".into())
}

/// Whether well-formed JSON has a NUL in one of its strings, which it can only
/// spell `\u0000`.
fn escapes_nul(json: &str) -> bool {
    let mut rest = json;
    while let Some((_, escape)) = rest.split_once('\\') {
        if escape.starts_with("u0000") {
            return true;
        }
        // Past the escaped character, which may itself be a backslash.
        rest = escape.get(1..).unwrap_or_default();
    }
    false
}

#[derive(Debug)]
pub(crate) struct Json<T>(pub T);

/// JSON known to be well formed, but not yet read as any type.
type Raw = axum::Json<Box<RawValue>>;

impl<T: DeserializeOwned> Json<T> {
    /// Reading the syntax first tells "not JSON" from "JSON of the wrong
    /// shape". `serde_json` alone does not: it calls a number where an enum
    /// belongs a syntax error.
    fn from_raw(axum::Json(raw): Raw) -> Result<Self, ApiError> {
        if escapes_nul(raw.get()) {
            return Err(nul());
        }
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
pub(crate) struct Path<T>(pub T);

impl<T: DeserializeOwned + Send, S: Send + Sync> FromRequestParts<S> for Path<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        let axum::extract::Path(value) =
            axum::extract::Path::<T>::from_request_parts(parts, state).await?;
        Ok(Self(value))
    }
}

#[derive(Debug)]
pub(crate) struct Query<T>(pub T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequestParts<S> for Query<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        if parts.uri.query().is_some_and(|q| q.contains("%00")) {
            return Err(nul());
        }
        let axum::extract::Query(value) =
            axum::extract::Query::<T>::from_request_parts(parts, state).await?;
        Ok(Self(value))
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        ApiError::Unreadable {
            status: rejection.status(),
            code: ProblemCode::BadRequest,
            detail: rejection.body_text(),
        }
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        let code = match &rejection {
            JsonRejection::JsonSyntaxError(_) => ProblemCode::MalformedJson,
            JsonRejection::MissingJsonContentType(_) => ProblemCode::UnsupportedMediaType,
            other if other.status() == StatusCode::PAYLOAD_TOO_LARGE => {
                ProblemCode::PayloadTooLarge
            }
            _ => ProblemCode::BadRequest,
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
            return ApiError::Internal(rejection.into());
        }
        ApiError::Unreadable {
            status: rejection.status(),
            code: ProblemCode::BadRequest,
            detail: rejection.body_text(),
        }
    }
}

/// One field of a partial update: absent from the body (keep what is there),
/// `null` (clear it), or a value. Declare it `#[serde(default)]`, with
/// `#[schema(value_type = Option<T>)]` for the contract.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Patch<T> {
    #[default]
    Keep,
    Clear,
    Set(T),
}

impl<T> Patch<T> {
    /// Whether the body named the field (as a value or as `null`).
    pub(crate) fn is_given(&self) -> bool {
        !matches!(self, Patch::Keep)
    }

    /// The value, if one was given.
    pub(crate) fn as_value(&self) -> Option<&T> {
        match self {
            Patch::Set(v) => Some(v),
            _ => None,
        }
    }

    /// For a field that cannot be cleared: `null` is a 422.
    pub(crate) fn required(self, field: &str) -> Result<Option<T>, ApiError> {
        match self {
            Patch::Keep => Ok(None),
            Patch::Clear => Err(ApiError::Validation(format!("{field} cannot be cleared"))),
            Patch::Set(v) => Ok(Some(v)),
        }
    }

    /// The field's new state, given what it holds now.
    pub(crate) fn or(self, current: Option<T>) -> Option<T> {
        match self {
            Patch::Keep => current,
            Patch::Clear => None,
            Patch::Set(v) => Some(v),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Option::<T>::deserialize(d)?.map_or(Patch::Clear, Patch::Set))
    }
}

#[cfg(test)]
mod patch_tests {
    use super::Patch;

    #[derive(serde::Deserialize)]
    struct Body {
        #[serde(default)]
        a: Patch<i32>,
    }

    fn parse(json: &str) -> Patch<i32> {
        serde_json::from_str::<Body>(json).unwrap().a
    }

    #[test]
    fn absent_null_and_a_value_are_three_states() {
        assert_eq!(parse("{}"), Patch::Keep);
        assert_eq!(parse(r#"{"a":null}"#), Patch::Clear);
        assert_eq!(parse(r#"{"a":3}"#), Patch::Set(3));
    }
}

#[cfg(test)]
mod nul_tests {
    use super::escapes_nul;

    #[test]
    fn only_the_escape_is_a_nul() {
        for nul in [
            r#""\u0000""#,
            r#"{"a\u0000":1}"#,
            r#""\\\u0000""#,
            r#""\n\u0000""#,
        ] {
            assert!(escapes_nul(nul), "{nul}");
        }
        for text in [r#""\\u0000""#, r#""u0000""#, r#""\u0001""#, r#""\"""#] {
            assert!(!escapes_nul(text), "{text}");
        }
    }
}
