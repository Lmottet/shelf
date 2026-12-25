//! What anyone reads, signed in or not: published Posts only. The one place the
//! public view of a Post is built.

use axum::{
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{
    BlogPostStatus,
    images::{self, Poster},
    references::{self, BlogReference},
    slug, updated_at,
};
use crate::{
    auth::Public,
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Path, Query},
    language::Language,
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
    /// The headline image, if the Post has one.
    poster: Option<Poster>,
}

/// A published Blog Post in full.
#[derive(Serialize, ToSchema)]
pub(crate) struct PublicBlogPost {
    #[serde(flatten)]
    summary: BlogPostSummary,
    /// Markdown.
    body: String,
    /// In the order the Admin gave them.
    references: Vec<BlogReference>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct BlogPostPage {
    posts: Vec<BlogPostSummary>,
    /// Pass it as `cursor` for the next page; null on the last.
    next_cursor: Option<String>,
}

/// A published row: what a [`BlogPostSummary`] shows, its place in the list,
/// and the body when one Post is read.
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
    body: Option<String>,
}

impl Row {
    fn summary(self, poster: Option<Poster>) -> BlogPostSummary {
        let r = self;
        BlogPostSummary {
            poster,
            title: r.title,
            slug: r.slug,
            excerpt: r.list_excerpt,
            language: r.language,
            author_name: r.author_name,
            published_at: r.published_at,
            updated_at: updated_at(Some(r.published_at), r.edited_at),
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

/// Which published Posts to read.
#[derive(Default)]
struct Selection<'a> {
    /// Only this one, its body included.
    slug: Option<&'a str>,
    language: Option<Language>,
    after: Option<Cursor>,
}

/// At most `limit` published Posts, newest publication first.
async fn load(db: &PgPool, which: Selection<'_>, limit: usize) -> Result<Vec<Row>, ApiError> {
    let rows = sqlx::query_as!(
        Row,
        r#"SELECT p.id, p.title, p.slug, p.list_excerpt, p.language AS "language: Language",
                  u.display_name::text AS "author_name!", p.published_at AS "published_at!",
                  p.edited_at, p.rating,
                  CASE WHEN $2::text IS NOT NULL THEN p.body END AS body
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           WHERE p.status = $1
             AND ($2::text IS NULL OR p.slug = $2)
             AND ($3::text IS NULL OR p.language = $3)
             AND ($4::timestamptz IS NULL OR (p.published_at, p.id) < ($4, $5::uuid))
           ORDER BY p.published_at DESC, p.id DESC
           LIMIT $6"#,
        BlogPostStatus::Published as BlogPostStatus,
        which.slug,
        which.language as Option<Language>,
        which.after.as_ref().map(|c| c.published_at),
        which.after.as_ref().map(|c| c.id),
        i64::try_from(limit).map_err(anyhow::Error::new)?,
    )
    .fetch_all(db)
    .await?;
    Ok(rows)
}

fn bad_request(detail: String) -> ApiError {
    ApiError::Unreadable {
        status: StatusCode::BAD_REQUEST,
        code: ProblemCode::BadRequest,
        detail,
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
    query: Result<Query<ListQuery>, ApiError>,
) -> Result<impl IntoResponse, ApiError> {
    // A NUL is a 422 to `Query`: here it is one more query that cannot be read.
    let Query(query) = query.map_err(|e| match e {
        ApiError::Validation(detail) => bad_request(detail),
        other => other,
    })?;
    let after = query
        .cursor
        .map(|raw| {
            Cursor::decode(&raw).ok_or_else(|| bad_request("the cursor could not be read".into()))
        })
        .transpose()?;
    let which = Selection {
        language: query.language,
        after,
        ..Selection::default()
    };
    // One more than a page, to know whether another follows.
    let mut rows = load(&state.db, which, PAGE_SIZE + 1).await?;
    let more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    let next_cursor = rows.last().filter(|_| more).map(|r| {
        Cursor {
            published_at: r.published_at,
            id: r.id,
        }
        .encode()
    });
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut posters = images::posters(
        &mut *state.db.acquire().await?,
        state.storage.as_deref(),
        &ids,
    )
    .await?;
    let page = BlogPostPage {
        posts: rows
            .into_iter()
            .map(|r| {
                let poster = posters.remove(&r.id);
                r.summary(poster)
            })
            .collect(),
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
    let which = Selection {
        slug: Some(&typed),
        ..Selection::default()
    };
    let mut row = load(&state.db, which, 1)
        .await?
        .pop()
        .ok_or(ApiError::NotFound)?;
    let body = row
        .body
        .take()
        .ok_or_else(|| anyhow::anyhow!("a Post read by slug without its body"))?;
    let references = references::of_posts(&mut *state.db.acquire().await?, &[row.id])
        .await?
        .remove(&row.id)
        .unwrap_or_default();
    let poster = images::posters(
        &mut *state.db.acquire().await?,
        state.storage.as_deref(),
        &[row.id],
    )
    .await?
    .remove(&row.id);
    let post = PublicBlogPost {
        body: images::with_urls(state.storage.as_deref(), row.id.into(), body),
        summary: row.summary(poster),
        references,
    };
    Ok((CACHE, Json(post)))
}
