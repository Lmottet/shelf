//! Blog Posts: what Admins write, and the lifecycle from draft to published.
//! [`admin`] writes them, [`lifecycle`] publishes them, [`references`] points
//! them at the catalogue, [`view`] is the one
//! place an Admin's view of a Post is built, and [`public`] the one place what
//! anyone reads is. [`images`] holds a Post's images and its Poster, and
//! [`tokens`] is how a stored body names them.

pub(crate) mod admin;
mod excerpt;
pub(crate) mod images;
pub(crate) mod lifecycle;
pub(crate) mod public;
pub(crate) mod references;
mod slug;
mod tokens;
pub(crate) mod view;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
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

/// The last edit, when it came after the first publication.
fn updated_at(
    published_at: Option<OffsetDateTime>,
    edited_at: OffsetDateTime,
) -> Option<OffsetDateTime> {
    published_at
        .filter(|published| edited_at > *published)
        .map(|_| edited_at)
}
