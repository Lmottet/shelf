//! The languages Shelf writes in: what a Blog Post is written in, and what a
//! User reads.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// French or English. Not an Edition's 3-letter code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Language {
    Fr,
    En,
}
