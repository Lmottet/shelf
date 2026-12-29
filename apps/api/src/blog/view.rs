//! The Admin's view of a Post.

use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    BlogPostStatus,
    images::{self, BlogImage, Poster},
    references::{self, BlogReference},
    updated_at,
};
use crate::{error::ApiError, ids::BlogPostId, language::Language, storage::Storage};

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

/// The Posts with these ids, in no particular order.
async fn load(
    db: &mut PgConnection,
    storage: Option<&Storage>,
    id: BlogPostId,
) -> Result<Vec<AdminBlogPost>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT p.id, p.status AS "status: BlogPostStatus", p.slug, p.title, p.excerpt,
                  p.list_excerpt, p.body, p.language AS "language: Language", p.rating,
                  u.display_name::text AS author_name, p.published_at, p.edited_at,
                  p.poster_image_id
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           WHERE p.id = $1"#,
        id.get(),
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut posters = images::posters(&mut *db, storage, &ids).await?;
    let mut images = images::of_posts(&mut *db, storage, &ids).await?;
    let mut references = references::of_posts(db, &ids).await?;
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
            poster: posters.remove(&r.id),
            images: images.remove(&r.id).unwrap_or_default(),
            references: references.remove(&r.id).unwrap_or_default(),
        })
        .collect())
}

/// A Blog Post as the Admins' list shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct AdminBlogPostSummary {
    id: Uuid,
    status: BlogPostStatus,
    /// The permalink.
    slug: String,
    title: String,
    language: Language,
    /// The author's display name; null until they choose one.
    author_name: Option<String>,
    /// The first publication.
    #[serde(with = "time::serde::rfc3339::option")]
    published_at: Option<OffsetDateTime>,
    /// The last edit, when it came after the first publication.
    #[serde(with = "time::serde::rfc3339::option")]
    updated_at: Option<OffsetDateTime>,
}

/// Every Post, most recently edited first.
pub(super) async fn all(db: &PgPool) -> Result<Vec<AdminBlogPostSummary>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT p.id, p.status AS "status: BlogPostStatus", p.slug, p.title,
                  p.language AS "language: Language", u.display_name::text AS author_name,
                  p.published_at, p.edited_at
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           ORDER BY p.edited_at DESC, p.id DESC"#,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| AdminBlogPostSummary {
            id: r.id,
            status: r.status,
            slug: r.slug,
            title: r.title,
            language: r.language,
            author_name: r.author_name,
            published_at: r.published_at,
            updated_at: updated_at(r.published_at, r.edited_at),
        })
        .collect())
}

pub(super) async fn one(
    db: &mut PgConnection,
    storage: Option<&Storage>,
    id: BlogPostId,
) -> Result<AdminBlogPost, ApiError> {
    load(db, storage, id).await?.pop().ok_or(ApiError::NotFound)
}
