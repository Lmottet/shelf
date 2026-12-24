//! A Post's References: the shared Editions, Series and Authors it points at, in
//! order, shown as cards from the live catalogue. The only writer of
//! `blog_post_references`. Nothing here reads any Library.

use std::collections::{HashMap, HashSet};

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use super::view::{self, AdminBlogPost};
use crate::{
    auth::AdminUser,
    editions::{self, Edition},
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Path},
    ids::BlogPostId,
    state::AppState,
};

const MAX_REFERENCES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BlogReferenceKind {
    Edition,
    Series,
    Author,
}

/// What an Admin points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlogReferenceInput {
    kind: BlogReferenceKind,
    id: Uuid,
}

/// A Series or an Author as a card names it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct BlogReferenceName {
    id: Uuid,
    name: String,
}

/// A Reference as its card: the catalogue's current metadata.
#[derive(Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum BlogReference {
    Edition { edition: Box<Edition> },
    Series { series: BlogReferenceName },
    Author { author: BlogReferenceName },
}

/// The ordered cards of each of these Posts; one with none has no entry.
pub(super) async fn of_posts(
    db: &PgPool,
    posts: &[Uuid],
) -> Result<HashMap<Uuid, Vec<BlogReference>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT r.post_id, r.edition_id,
                  s.id AS "series_id?", s.name AS "series_name?",
                  a.id AS "author_id?", a.name AS "author_name?"
           FROM blog_post_references r
           LEFT JOIN series s ON s.id = r.series_id
           LEFT JOIN authors a ON a.id = r.author_id
           WHERE r.post_id = ANY($1)
           ORDER BY r.post_id, r.position"#,
        posts,
    )
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().filter_map(|r| r.edition_id).collect();
    let editions = editions::by_ids(db, &ids).await?;
    let mut cards: HashMap<Uuid, Vec<BlogReference>> = HashMap::new();
    for row in rows {
        let named = |id: Option<Uuid>, name: Option<String>| {
            id.zip(name)
                .map(|(id, name)| BlogReferenceName { id, name })
        };
        let card = if let Some(id) = row.edition_id {
            editions.get(&id).map(|edition| BlogReference::Edition {
                edition: Box::new(edition.clone()),
            })
        } else if let Some(series) = named(row.series_id, row.series_name) {
            Some(BlogReference::Series { series })
        } else {
            named(row.author_id, row.author_name).map(|author| BlogReference::Author { author })
        };
        if let Some(card) = card {
            cards.entry(row.post_id).or_default().push(card);
        }
    }
    Ok(cards)
}

/// Hold the Posts referencing `target`, a Series or an Author, until commit.
/// Whatever writes Reference rows without saving a Post asks for them first,
/// after its own targets and before any row: a merge, which moves them, and a
/// deletion, whose cascade takes them.
///
/// The caller holds `target` `FOR UPDATE`, so that no Post starts referencing
/// it meanwhile.
pub(crate) async fn lock_posts(tx: &mut PgConnection, target: Uuid) -> Result<Vec<Uuid>, ApiError> {
    // An id is a Series' or an Author's, never both.
    let posts = sqlx::query_scalar!(
        "SELECT id FROM blog_posts
         WHERE id IN (SELECT post_id FROM blog_post_references
                      WHERE series_id = $1 OR author_id = $1)
         ORDER BY id FOR UPDATE",
        target,
    )
    .fetch_all(tx)
    .await?;
    Ok(posts)
}

/// Point the References to `from`, a Series or an Author being merged, at
/// `into`. A Post referencing both keeps one, in the earlier place. Changing
/// what the catalogue calls a thing is not an edit of the Post.
///
/// The caller holds both rows `FOR UPDATE`, and deletes `from` afterwards in the
/// same transaction.
pub(crate) async fn repoint(tx: &mut PgConnection, from: Uuid, into: Uuid) -> Result<(), ApiError> {
    // So that no save, merge or deletion moves their rows in between.
    let posts = lock_posts(tx, from).await?;
    // Where both are referenced, the later one goes first, so that the move
    // below never references `into` twice.
    sqlx::query!(
        "DELETE FROM blog_post_references r USING blog_post_references other
         WHERE r.post_id = ANY($3) AND other.post_id = r.post_id
           AND (r.series_id IN ($1, $2) OR r.author_id IN ($1, $2))
           AND (other.series_id IN ($1, $2) OR other.author_id IN ($1, $2))
           AND r.position > other.position",
        from,
        into,
        &posts,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE blog_post_references
         SET series_id = CASE WHEN series_id = $1 THEN $2 ELSE series_id END,
             author_id = CASE WHEN author_id = $1 THEN $2 ELSE author_id END
         WHERE series_id = $1 OR author_id = $1",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE blog_post_references r SET position = n.place
         FROM (SELECT post_id, position,
                      row_number() OVER (PARTITION BY post_id ORDER BY position)::int AS place
               FROM blog_post_references WHERE post_id = ANY($1)) n
         WHERE r.post_id = n.post_id AND r.position = n.position AND r.position <> n.place",
        &posts,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// What a Reference points at, as its row holds it: exactly one of the three is
/// set.
#[derive(PartialEq)]
struct ReferenceTarget {
    edition: Option<Uuid>,
    series: Option<Uuid>,
    author: Option<Uuid>,
}

impl From<BlogReferenceInput> for ReferenceTarget {
    fn from(input: BlogReferenceInput) -> Self {
        let of = |kind| (input.kind == kind).then_some(input.id);
        Self {
            edition: of(BlogReferenceKind::Edition),
            series: of(BlogReferenceKind::Series),
            author: of(BlogReferenceKind::Author),
        }
    }
}

/// Refuse a target that is not in the shared catalogue, and hold the others
/// until commit, so that none is deleted or merged away under the write. A
/// manual Edition is refused like an unknown id: it stays private.
///
/// Targets are locked before any Post, here and by [`lock_posts`]'s callers, and
/// in id order like a merge locks its pair: a save, a merge and a deletion
/// cannot deadlock.
async fn hold_targets(tx: &mut PgConnection, targets: &[ReferenceTarget]) -> Result<(), ApiError> {
    let editions: Vec<Uuid> = targets.iter().filter_map(|t| t.edition).collect();
    let series: Vec<Uuid> = targets.iter().filter_map(|t| t.series).collect();
    let authors: Vec<Uuid> = targets.iter().filter_map(|t| t.author).collect();
    let found_editions = sqlx::query_scalar!(
        "SELECT id FROM editions WHERE id = ANY($1) AND created_by IS NULL ORDER BY id FOR KEY SHARE",
        &editions,
    )
    .fetch_all(&mut *tx)
    .await?;
    let found_series = sqlx::query_scalar!(
        "SELECT id FROM series WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
        &series,
    )
    .fetch_all(&mut *tx)
    .await?;
    let found_authors = sqlx::query_scalar!(
        "SELECT id FROM authors WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
        &authors,
    )
    .fetch_all(&mut *tx)
    .await?;
    let found = found_editions.len() + found_series.len() + found_authors.len();
    if found < targets.len() {
        return Err(ApiError::Refused {
            code: ProblemCode::ReferenceNotFound,
            detail: "a Reference names nothing in the shared catalogue".into(),
        });
    }
    Ok(())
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
pub(crate) async fn set(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BlogPostId>,
    Json(input): Json<Vec<BlogReferenceInput>>,
) -> Result<Json<AdminBlogPost>, ApiError> {
    let mut seen = HashSet::new();
    let targets: Vec<ReferenceTarget> = input
        .into_iter()
        .filter(|r| seen.insert(*r))
        .map(ReferenceTarget::from)
        .collect();
    if targets.len() > MAX_REFERENCES {
        return Err(ApiError::Validation(format!(
            "a Post takes at most {MAX_REFERENCES} References"
        )));
    }

    let mut tx = state.db.begin().await?;
    // Held before the Post, but an unknown Post is still told first.
    let held = hold_targets(&mut tx, &targets).await;
    sqlx::query!(
        "SELECT id FROM blog_posts WHERE id = $1 FOR UPDATE",
        id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    held?;
    let current = sqlx::query_as!(
        ReferenceTarget,
        "SELECT edition_id AS edition, series_id AS series, author_id AS author
         FROM blog_post_references WHERE post_id = $1 ORDER BY position",
        id.get(),
    )
    .fetch_all(&mut *tx)
    .await?;
    // Saving what is already there is not an edit.
    if targets != current {
        // All rows go before any comes back, so no place or target is ever
        // taken twice.
        sqlx::query!(
            "DELETE FROM blog_post_references WHERE post_id = $1",
            id.get()
        )
        .execute(&mut *tx)
        .await?;
        let editions: Vec<Option<Uuid>> = targets.iter().map(|t| t.edition).collect();
        let series: Vec<Option<Uuid>> = targets.iter().map(|t| t.series).collect();
        let authors: Vec<Option<Uuid>> = targets.iter().map(|t| t.author).collect();
        sqlx::query!(
            "INSERT INTO blog_post_references (post_id, position, edition_id, series_id, author_id)
             SELECT $1, position::int, edition_id, series_id, author_id
             FROM unnest($2::uuid[], $3::uuid[], $4::uuid[])
                  WITH ORDINALITY AS t (edition_id, series_id, author_id, position)",
            id.get(),
            &editions as &[Option<Uuid>],
            &series as &[Option<Uuid>],
            &authors as &[Option<Uuid>],
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "UPDATE blog_posts SET edited_at = $2 WHERE id = $1",
            id.get(),
            state.clock.now(),
        )
        .execute(&mut *tx)
        .await?;
    }
    // Before the view asks the pool for another connection.
    tx.commit().await?;
    Ok(Json(view::one(&state, id).await?))
}
