//! Blog Posts: what Admins write, and the lifecycle from draft to published.
//! [`admin`] writes them, [`lifecycle`] publishes them, and [`view`] is the one
//! place an Admin's view of a Post is built.

pub(crate) mod admin;
mod excerpt;
pub(crate) mod lifecycle;
mod slug;
pub(crate) mod view;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The language a Post is written in. Not an Edition's 3-letter code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Language {
    Fr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum BlogPostStatus {
    Draft,
    Published,
}
