//! Publishing and unpublishing. Neither counts as an edit of the Post.

use axum::extract::State;

use super::{
    BlogPostStatus,
    view::{self, AdminBlogPost},
};
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Path},
    ids::BlogPostId,
    state::AppState,
};

/// A published Post has a body: asked when publishing it, and of every edit
/// while it is published.
pub(super) fn require_body(body: &str) -> Result<(), ApiError> {
    if body.trim().is_empty() {
        return Err(ApiError::Refused {
            code: ProblemCode::PostBodyBlank,
            detail: "a published Post needs a body".into(),
        });
    }
    Ok(())
}

/// Publish a Blog Post.
///
/// The first publication dates the Post and freezes its slug; publishing again
/// keeps both. A published Post is answered as it is.
#[utoipa::path(
    post,
    operation_id = "publish_blog_post",
    path = "/admin/blog/posts/{id}/publish",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    responses(
        (status = 200, description = "The published Post", body = AdminBlogPost),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The body is blank (`post_body_blank`), or the author has no display name (`author_unnamed`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn publish(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    let mut tx = state.db.begin().await?;
    let post = sqlx::query!(
        r#"SELECT p.status AS "status: BlogPostStatus", p.body,
                  u.display_name IS NOT NULL AS "named!"
           FROM blog_posts p JOIN users u ON u.id = p.author_id
           WHERE p.id = $1
           FOR UPDATE OF p"#,
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if post.status == BlogPostStatus::Draft {
        require_body(&post.body)?;
        if !post.named {
            return Err(ApiError::Refused {
                code: ProblemCode::AuthorUnnamed,
                detail: "the author must choose a display name first".into(),
            });
        }
        sqlx::query!(
            "UPDATE blog_posts SET status = $2, published_at = COALESCE(published_at, $3)
             WHERE id = $1",
            id.get(),
            BlogPostStatus::Published as BlogPostStatus,
            state.clock.now(),
        )
        .execute(&mut *tx)
        .await?;
    }
    let post = view::one(&mut tx, state.storage.as_deref(), id).await?;
    tx.commit().await?;
    Ok(Json(post))
}

/// Unpublish a Blog Post.
///
/// It returns to draft. Its publication date and frozen slug stay.
#[utoipa::path(
    post,
    operation_id = "unpublish_blog_post",
    path = "/admin/blog/posts/{id}/unpublish",
    tag = "blog",
    params(("id" = Uuid, Path, description = "Blog Post id")),
    responses(
        (status = 200, description = "The Post, now a draft", body = AdminBlogPost),
        (status = 404, description = "No such Post", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn unpublish(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    let mut tx = state.db.begin().await?;
    sqlx::query!(
        "UPDATE blog_posts SET status = $2 WHERE id = $1",
        id.get(),
        BlogPostStatus::Draft as BlogPostStatus,
    )
    .execute(&mut *tx)
    .await?;
    // No row: the view answers 404.
    let post = view::one(&mut tx, state.storage.as_deref(), id).await?;
    tx.commit().await?;
    Ok(Json(post))
}
