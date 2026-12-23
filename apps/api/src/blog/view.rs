//! The Admin's view of a Post.

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    BlogPostStatus, Language,
    images::{self, BlogImage, Poster},
    references::{self, BlogReference},
};
use crate::{error::ApiError, ids::BlogPostId, state::AppState};

/// A Blog Post as Admins see it, drafts included.
#[derive(Serialize, ToSchema)]
pub(crate) struct AdminBlogPost {
    id: Uuid,
    status: BlogPostStatus,
    /// The permalink.
    slug: String,
    /// The Post has been published once, so its slug no longer changes.
    slug_frozen: bool,
    title: String,
    /// What an Admin wrote as the excerpt, if anything.
    excerpt: Option<String>,
    /// The summary the list shows: `excerpt`, or else the start of the body
    /// as plain text.
    list_excerpt: String,
    /// Markdown.
    body: String,
    language: Language,
    /// The Post's own verdict, 1 to 5.
    rating: Option<i16>,
    /// The author's display name; null until they choose one.
    author_name: Option<String>,
    /// The first publication.
    #[serde(with = "time::serde::rfc3339::option")]
    published_at: Option<OffsetDateTime>,
    /// The last edit, when it came after the first publication.
    #[serde(with = "time::serde::rfc3339::option")]
    updated_at: Option<OffsetDateTime>,
    /// The image the Poster is.
    poster_image_id: Option<Uuid>,
    /// Null without one, and when the server has no image storage.
    poster: Option<Poster>,
    /// Every image uploaded to the Post.
    images: Vec<BlogImage>,
    /// In the order the Admin gave them.
    references: Vec<BlogReference>,
}

/// The last edit, when it came after the first publication.
pub(super) fn updated_at(
    published_at: Option<OffsetDateTime>,
    edited_at: OffsetDateTime,
) -> Option<OffsetDateTime> {
    published_at
        .filter(|published| edited_at > *published)
        .map(|_| edited_at)
}

/// Every Post, or the one with this id, most recently edited first.
async fn load(state: &AppState, id: Option<BlogPostId>) -> Result<Vec<AdminBlogPost>, ApiError> {
    let storage = state.storage.as_deref();
    let rows = sqlx::query!(
        r#"SELECT p.id, p.status AS "status: BlogPostStatus", p.slug, p.title, p.excerpt,
                  p.list_excerpt, p.body, p.language AS "language: Language", p.rating,
                  u.display_name::text AS author_name, p.published_at, p.edited_at,
                  p.poster_image_id, p.poster_alt, i.object_key AS "poster_key?"
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           LEFT JOIN blog_images i ON i.id = p.poster_image_id
           WHERE $1::uuid IS NULL OR p.id = $1
           ORDER BY p.edited_at DESC, p.id DESC"#,
        id.map(BlogPostId::get),
    )
    .fetch_all(&state.db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut images = images::of_posts(&state.db, storage, &ids).await?;
    let mut references = references::of_posts(&state.db, &ids).await?;
    Ok(rows
        .into_iter()
        .map(|r| AdminBlogPost {
            id: r.id,
            status: r.status,
            slug: r.slug,
            slug_frozen: r.published_at.is_some(),
            title: r.title,
            excerpt: r.excerpt,
            list_excerpt: r.list_excerpt,
            body: images::with_urls(storage, r.id.into(), r.body),
            language: r.language,
            rating: r.rating,
            author_name: r.author_name,
            published_at: r.published_at,
            updated_at: updated_at(r.published_at, r.edited_at),
            poster_image_id: r.poster_image_id,
            poster: images::poster(storage, r.poster_key, r.poster_alt),
            images: images.remove(&r.id).unwrap_or_default(),
            references: references.remove(&r.id).unwrap_or_default(),
        })
        .collect())
}

pub(super) async fn all(state: &AppState) -> Result<Vec<AdminBlogPost>, ApiError> {
    load(state, None).await
}

pub(super) async fn one(state: &AppState, id: BlogPostId) -> Result<AdminBlogPost, ApiError> {
    load(state, Some(id)).await?.pop().ok_or(ApiError::NotFound)
}
