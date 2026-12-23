//! What anyone reads, signed in or not: published Posts only. The one place the
//! public view of a Post is built.

use axum::{extract::State, http::header, response::IntoResponse};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{BlogPostStatus, Language, slug, view};
use crate::{
    auth::Public,
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Path, Query},
    state::AppState,
};

const PAGE_SIZE: usize = 20;

/// Set by the handlers over the middleware's `no-store`, on a 200 only.
const CACHE: [(header::HeaderName, &str); 1] = [(
    header::CACHE_CONTROL,
    "public, max-age=300, stale-while-revalidate=86400",
)];

/// A published Blog Post as the list shows it.
#[derive(Serialize, ToSchema)]
pub(crate) struct BlogPostSummary {
    title: String,
    /// The permalink.
    slug: String,
    /// What an Admin wrote, or else the start of the body as plain text.
    excerpt: String,
    language: Language,
    /// The author's display name.
    author_name: String,
    /// The first publication.
    #[serde(with = "time::serde::rfc3339")]
    published_at: OffsetDateTime,
    /// The last edit, when it came after the first publication.
    #[serde(with = "time::serde::rfc3339::option")]
    updated_at: Option<OffsetDateTime>,
    /// The Post's own verdict, 1 to 5.
    rating: Option<i16>,
}

/// A published Blog Post in full.
#[derive(Serialize, ToSchema)]
pub(crate) struct PublicBlogPost {
    #[serde(flatten)]
    summary: BlogPostSummary,
    /// Markdown.
    body: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct BlogPostPage {
    posts: Vec<BlogPostSummary>,
    /// Pass it as `cursor` for the next page; null on the last.
    next_cursor: Option<String>,
}

/// A published row, the columns of a [`BlogPostSummary`] and its place in the
/// list.
struct Row {
    id: Uuid,
    title: String,
    slug: String,
    list_excerpt: String,
    language: Language,
    author_name: String,
    published_at: OffsetDateTime,
    edited_at: OffsetDateTime,
    rating: Option<i16>,
}

impl From<Row> for BlogPostSummary {
    fn from(r: Row) -> Self {
        Self {
            title: r.title,
            slug: r.slug,
            excerpt: r.list_excerpt,
            language: r.language,
            author_name: r.author_name,
            published_at: r.published_at,
            updated_at: view::updated_at(Some(r.published_at), r.edited_at),
            rating: r.rating,
        }
    }
}

/// Where a page ends: the next one starts after this Post. Opaque on the wire.
struct Cursor {
    published_at: OffsetDateTime,
    id: Uuid,
}

impl Cursor {
    fn encode(&self) -> String {
        // Nanoseconds: what the database holds comes back to the same instant.
        let at = self.published_at.unix_timestamp_nanos();
        URL_SAFE_NO_PAD.encode(format!("{at} {}", self.id))
    }

    fn decode(raw: &str) -> Option<Self> {
        let text = String::from_utf8(URL_SAFE_NO_PAD.decode(raw).ok()?).ok()?;
        let (at, id) = text.split_once(' ')?;
        let published_at = OffsetDateTime::from_unix_timestamp_nanos(at.parse().ok()?).ok()?;
        // No Post is older than that, and Postgres cannot hold every year
        // `time` can.
        (published_at >= OffsetDateTime::UNIX_EPOCH).then_some(())?;
        Some(Self {
            published_at,
            id: id.parse().ok()?,
        })
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ListQuery {
    /// Only the Posts written in this language.
    language: Option<Language>,
    /// The `next_cursor` of the page before.
    cursor: Option<String>,
}

/// The published Blog Posts.
///
/// Newest publication first, 20 to a page. Open to anyone; a signed-in caller
/// gets the same answer.
#[utoipa::path(
    get,
    operation_id = "list_blog_posts",
    path = "/blog/posts",
    tag = "blog",
    params(ListQuery),
    responses(
        (status = 200, description = "A page of Posts", body = BlogPostPage),
        (status = 400, description = "The language or the cursor could not be read", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list(
    _: Public,
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let after = query
        .cursor
        .map(|raw| {
            Cursor::decode(&raw).ok_or_else(|| ApiError::Unreadable {
                status: axum::http::StatusCode::BAD_REQUEST,
                code: ProblemCode::BadRequest,
                detail: "the cursor could not be read".into(),
            })
        })
        .transpose()?;
    // One more than a page, to know whether another follows.
    let mut rows = sqlx::query_as!(
        Row,
        r#"SELECT p.id, p.title, p.slug, p.list_excerpt, p.language AS "language: Language",
                  u.display_name::text AS "author_name!", p.published_at AS "published_at!",
                  p.edited_at, p.rating
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           WHERE p.status = $1
             AND ($2::text IS NULL OR p.language = $2)
             AND ($3::timestamptz IS NULL OR (p.published_at, p.id) < ($3, $4::uuid))
           ORDER BY p.published_at DESC, p.id DESC
           LIMIT $5"#,
        BlogPostStatus::Published as BlogPostStatus,
        query.language as Option<Language>,
        after.as_ref().map(|c| c.published_at),
        after.as_ref().map(|c| c.id),
        i64::try_from(PAGE_SIZE + 1).map_err(anyhow::Error::new)?,
    )
    .fetch_all(&state.db)
    .await?;
    let more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    let next_cursor = rows.last().filter(|_| more).map(|r| {
        Cursor {
            published_at: r.published_at,
            id: r.id,
        }
        .encode()
    });
    let page = BlogPostPage {
        posts: rows.into_iter().map(BlogPostSummary::from).collect(),
        next_cursor,
    };
    Ok((CACHE, Json(page)))
}

/// One published Blog Post, by its slug.
///
/// Open to anyone; a signed-in caller gets the same answer.
#[utoipa::path(
    get,
    operation_id = "get_blog_post",
    path = "/blog/posts/{slug}",
    tag = "blog",
    params(("slug" = String, Path, description = "Blog Post slug")),
    responses(
        (status = 200, description = "The Post", body = PublicBlogPost),
        (status = 404, description = "No published Post has this slug", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    _: Public,
    State(state): State<AppState>,
    Path(typed): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    // What is not a slug names no Post, and may be what Postgres cannot hold.
    if !slug::is_valid(&typed) {
        return Err(ApiError::NotFound);
    }
    let row = sqlx::query!(
        r#"SELECT p.id, p.title, p.slug, p.list_excerpt, p.language AS "language: Language",
                  u.display_name::text AS "author_name!", p.published_at AS "published_at!",
                  p.edited_at, p.rating, p.body
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           WHERE p.slug = $1 AND p.status = $2"#,
        typed,
        BlogPostStatus::Published as BlogPostStatus,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let summary = Row {
        id: row.id,
        title: row.title,
        slug: row.slug,
        list_excerpt: row.list_excerpt,
        language: row.language,
        author_name: row.author_name,
        published_at: row.published_at,
        edited_at: row.edited_at,
        rating: row.rating,
    };
    let post = PublicBlogPost {
        summary: summary.into(),
        body: row.body,
    };
    Ok((CACHE, Json(post)))
}
