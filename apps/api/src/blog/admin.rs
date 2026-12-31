//! Writing Posts: create, read, edit and delete. Either Admin may do any of it
//! to any Post.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use super::{
    BlogPostStatus, excerpt,
    images::{self, PosterChoice, StoredPoster},
    lifecycle,
    references::{self, BlogReferenceInput},
    slug,
    view::{self, AdminBlogPost, AdminBlogPostSummary},
};
use crate::{
    auth::AdminUser,
    error::{self, ApiError, Problem, ProblemCode},
    extract::{Json, Patch, Path},
    ids::BlogPostId,
    language::Language,
    state::AppState,
    text,
};

const MAX_TITLE_CHARS: usize = crate::limits::POST_TITLE_CHARS;
const MAX_EXCERPT_CHARS: usize = crate::limits::POST_EXCERPT_CHARS;
const MAX_BODY_CHARS: usize = crate::limits::POST_BODY_CHARS;
const SLUG_TAKEN: &str = "another Post already has this slug";

fn title(raw: &str) -> Result<String, ApiError> {
    text::typed(raw, MAX_TITLE_CHARS).ok_or_else(|| {
        ApiError::Validation(format!("title must be 1 to {MAX_TITLE_CHARS} characters"))
    })
}

/// A blank excerpt is none.
fn typed_excerpt(raw: Option<String>) -> Result<Option<String>, ApiError> {
    let Some(raw) = raw else { return Ok(None) };
    let typed = raw.trim();
    if typed.chars().count() > MAX_EXCERPT_CHARS {
        return Err(ApiError::Validation(format!(
            "excerpt must be at most {MAX_EXCERPT_CHARS} characters"
        )));
    }
    Ok((!typed.is_empty()).then(|| typed.to_string()))
}

/// Kept as typed: indentation means something in Markdown.
fn body(raw: String) -> Result<String, ApiError> {
    if raw.chars().count() > MAX_BODY_CHARS {
        return Err(ApiError::Validation(format!(
            "body must be at most {MAX_BODY_CHARS} characters"
        )));
    }
    Ok(raw)
}

fn rating(raw: Option<i16>) -> Result<Option<i16>, ApiError> {
    if raw.is_some_and(|r| !(1..=5).contains(&r)) {
        return Err(ApiError::Validation("rating must be 1 to 5".into()));
    }
    Ok(raw)
}

fn typed_slug(raw: String) -> Result<String, ApiError> {
    if !slug::is_valid(&raw) {
        return Err(ApiError::Validation(
            "slug must be up to 80 lowercase letters and digits, in words joined by single hyphens"
                .into(),
        ));
    }
    Ok(raw)
}

fn list_excerpt(excerpt: Option<&str>, body: &str) -> String {
    excerpt.map_or_else(|| excerpt::from_body(body), str::to_string)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewBlogPost {
    /// Not blank, at most 200 characters.
    title: String,
    language: Language,
    /// Lowercase ASCII words joined by hyphens, at most 80 characters. Made
    /// from the title when absent.
    slug: Option<String>,
    /// At most 300 characters.
    excerpt: Option<String>,
    /// Markdown, at most 100,000 characters.
    body: Option<String>,
    /// 1 to 5.
    rating: Option<i16>,
}

/// Create a draft Blog Post.
///
/// The caller is its author. Without a `slug`, one is made from the title, with
/// a number when another Post has it.
#[utoipa::path(
    post,
    operation_id = "create_blog_post",
    path = "/admin/blog/posts",
    tag = "blog",
    request_body = NewBlogPost,
    responses(
        (status = 201, description = "The new draft", body = AdminBlogPost),
        (status = 409, description = "Another Post has this slug", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A field does not fit its limits", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<NewBlogPost>,
) -> Result<(StatusCode, Json<AdminBlogPost>), ApiError> {
    let title = title(&input.title)?;
    let typed = input.slug.map(typed_slug).transpose()?;
    let excerpt = typed_excerpt(input.excerpt)?;
    let body = body(input.body.unwrap_or_default())?;
    let rating = rating(input.rating)?;
    let list_excerpt = list_excerpt(excerpt.as_deref(), &body);
    let base = slug::from_title(&title);
    let id = BlogPostId::new();
    let now = state.clock.now();

    let mut tx = state.db.begin().await?;
    // A generated slug moves to the next number until one is free, also when
    // another request takes it first. A typed one has a single try.
    for n in 1.. {
        let slug = typed.clone().unwrap_or_else(|| slug::candidate(&base, n));
        let inserted = sqlx::query!(
            "INSERT INTO blog_posts (id, author_id, status, title, slug, excerpt, list_excerpt,
                                     body, language, rating, edited_at, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)
             ON CONFLICT (slug) DO NOTHING",
            id.get(),
            admin.0.id.get(),
            BlogPostStatus::Draft as BlogPostStatus,
            title,
            slug,
            excerpt,
            list_excerpt,
            body,
            input.language as Language,
            rating,
            now,
        )
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 1 {
            break;
        }
        if typed.is_some() {
            return Err(ApiError::Conflict(SLUG_TAKEN.into()));
        }
    }
    let post = view::one(&mut tx, state.storage.as_deref(), id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(post)))
}

/// Every Blog Post.
///
/// Drafts and published Posts, most recently edited first.
#[utoipa::path(
    get,
    operation_id = "list_admin_blog_posts",
    path = "/admin/blog/posts",
    tag = "blog",
    responses((status = 200, description = "Every Post", body = Vec<AdminBlogPostSummary>))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<AdminBlogPostSummary>>, ApiError> {
    Ok(Json(view::all(&state.db).await?))
}

/// One Blog Post.
///
/// A draft as much as a published Post.
#[utoipa::path(
    get,
    operation_id = "get_admin_blog_post",
    path = "/admin/blog/posts/{id}",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    responses(
        (status = 200, description = "The Post", body = AdminBlogPost),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    Ok(Json(
        view::one(
            &mut *state.db.acquire().await?,
            state.storage.as_deref(),
            id,
        )
        .await?,
    ))
}

/// An absent field stays as it is; `null` clears an optional one.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlogPostChanges {
    /// Not blank, at most 200 characters. The slug stays.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    title: Patch<String>,
    /// Only while the Post has never been published.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    slug: Patch<String>,
    /// At most 300 characters.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    excerpt: Patch<String>,
    /// Markdown, at most 100,000 characters.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    body: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<Language>)]
    language: Patch<Language>,
    /// 1 to 5.
    #[serde(default)]
    #[schema(value_type = Option<i16>)]
    rating: Patch<i16>,
    #[serde(default)]
    #[schema(value_type = Option<PosterChoice>)]
    poster: Patch<PosterChoice>,
}

/// What an Admin can change of a Post.
#[derive(Clone, PartialEq)]
struct Content {
    title: String,
    slug: String,
    excerpt: Option<String>,
    body: String,
    language: Language,
    rating: Option<i16>,
    poster: Option<StoredPoster>,
}

impl BlogPostChanges {
    /// `stored` puts a body as typed in the form it is kept in, which is what
    /// the limit is on.
    fn apply(self, current: Content, stored: impl Fn(&str) -> String) -> Result<Content, ApiError> {
        Ok(Content {
            title: match self.title.required("title")? {
                Some(t) => title(&t)?,
                None => current.title,
            },
            slug: match self.slug.required("slug")? {
                Some(s) => typed_slug(s)?,
                None => current.slug,
            },
            excerpt: typed_excerpt(self.excerpt.or(current.excerpt))?,
            body: body(stored(
                &self.body.or(Some(current.body)).unwrap_or_default(),
            ))?,
            language: self
                .language
                .required("language")?
                .unwrap_or(current.language),
            rating: rating(self.rating.or(current.rating))?,
            poster: match self.poster {
                Patch::Keep => current.poster,
                Patch::Clear => None,
                Patch::Set(choice) => Some(choice.checked()?),
            },
        })
    }
}

/// Edit a Blog Post.
///
/// Published or not: only what the body names changes. A published Post keeps
/// a body. An image the Post has not used for 30 days is removed by a later edit.
#[utoipa::path(
    patch,
    operation_id = "update_blog_post",
    path = "/admin/blog/posts/{id}",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    request_body = BlogPostChanges,
    responses(
        (status = 200, description = "The Post as it now is", body = AdminBlogPost),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another Post has this slug", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A field does not fit its limits, the slug is frozen (`slug_frozen`), the body of a published Post would be blank (`post_body_blank`), or the Poster is not a confirmed image of this Post (`poster_image`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
    Json(changes): Json<BlogPostChanges>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    let mut tx = state.db.begin().await?;
    let row = sqlx::query!(
        r#"SELECT status AS "status: BlogPostStatus", title, slug, excerpt, body,
                  language AS "language: Language", rating, published_at, edited_at, poster_image_id, poster_alt
           FROM blog_posts WHERE id = $1 FOR UPDATE"#,
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let saved = Content {
        title: row.title,
        slug: row.slug,
        excerpt: row.excerpt,
        body: row.body,
        language: row.language,
        rating: row.rating,
        poster: row
            .poster_image_id
            .zip(row.poster_alt)
            .map(|(image_id, alt)| StoredPoster { image_id, alt }),
    };
    // Only a Poster this request names is checked: other edits need none.
    let chosen = changes.poster.as_value().map(|c| c.image_id);
    let names = images::confirmed_names(&mut tx, id).await?;
    let storage = state.storage.as_deref();
    let tokens = |body: &str| images::with_tokens(storage, id, &names, body);
    // The same text, with an image typed before it was confirmed now a token.
    let current = Content {
        body: tokens(&saved.body),
        ..saved.clone()
    };
    let next = changes.apply(current.clone(), tokens)?;
    if let Some(image) = chosen {
        images::require_confirmed(&mut tx, id, image).await?;
    }
    if row.status == BlogPostStatus::Published {
        lifecycle::require_body(&next.body)?;
    }
    if row.published_at.is_some() && next.slug != current.slug {
        return Err(ApiError::Refused {
            code: ProblemCode::SlugFrozen,
            detail: "the slug of a published Post no longer changes".into(),
        });
    }
    if next != saved {
        // Saving what is already there is not an edit.
        let edited_at = if next == current {
            row.edited_at
        } else {
            state.clock.now()
        };
        sqlx::query!(
            "UPDATE blog_posts
             SET title = $2, slug = $3, excerpt = $4, list_excerpt = $5, body = $6,
                 language = $7, rating = $8, edited_at = $9, poster_image_id = $10,
                 poster_alt = $11
             WHERE id = $1",
            id.get(),
            next.title,
            next.slug,
            next.excerpt,
            list_excerpt(next.excerpt.as_deref(), &next.body),
            next.body,
            next.language as Language,
            next.rating,
            edited_at,
            next.poster.as_ref().map(|p| p.image_id),
            next.poster.as_ref().map(|p| p.alt.as_str()),
        )
        .execute(&mut *tx)
        .await
        .map_err(error::taken("blog_posts_slug_key", SLUG_TAKEN))?;
    }
    // Committed before the sweep, which calls storage on its own. A failure
    // from here on loses only the answer of an edit that can be sent again.
    tx.commit().await?;
    let post = view::one(
        &mut *state.db.acquire().await?,
        state.storage.as_deref(),
        id,
    )
    .await;
    images::sweep_later(&state, id);
    Ok(Json(post?))
}

/// Set a Blog Post's References.
///
/// The ordered list replaces the one the Post had. A target listed twice keeps
/// its first place. At most 30.
#[utoipa::path(
    put,
    operation_id = "set_blog_post_references",
    path = "/admin/blog/posts/{id}/references",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    request_body = Vec<BlogReferenceInput>,
    responses(
        (status = 200, description = "The Post with its new References", body = AdminBlogPost),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "More than 30 References, or one is not in the shared catalogue (`reference_not_found`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set_references(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
    Json(input): Json<Vec<BlogReferenceInput>>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    let mut tx = state.db.begin().await?;
    references::replace(&mut tx, id, input, state.clock.now()).await?;
    let post = view::one(&mut tx, state.storage.as_deref(), id).await?;
    tx.commit().await?;
    Ok(Json(post))
}

/// Delete a Blog Post.
///
/// For good, its images with it: there is no undoing it.
#[utoipa::path(
    delete,
    operation_id = "delete_blog_post",
    path = "/admin/blog/posts/{id}",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Image storage failed, so the Post is kept, as a draft (`image_storage_failed`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
) -> Result<StatusCode, ApiError> {
    // The objects first, while the Post still says where they are.
    if let Some(storage) = state.storage.as_deref() {
        // Out of readers' sight before that: should storage fail halfway, no one
        // meets a Post with images missing, and the delete can be sent again.
        let hidden = sqlx::query!(
            "UPDATE blog_posts SET status = $2 WHERE id = $1",
            id.get(),
            BlogPostStatus::Draft as BlogPostStatus,
        )
        .execute(&state.db)
        .await?;
        if hidden.rows_affected() == 0 {
            return Err(ApiError::NotFound);
        }
        images::remove_all(&state, storage, id).await?;
    }
    let deleted = sqlx::query!("DELETE FROM blog_posts WHERE id = $1", id.get())
        .execute(&state.db)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
