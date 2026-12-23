//! Authors: the people who wrote an Edition, shared by every Edition of theirs.

pub(crate) mod links;

use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use self::links::AuthorRef;
use crate::{
    auth::AuthUser,
    editions::{self, Edition},
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
    ids::AuthorId,
    state::AppState,
    typeahead,
};

// ---- Reads -------------------------------------------------------------------

/// Suggest Authors.
///
/// The Authors whose name contains `q`, ignoring case, accents and spacing:
/// those starting with it first, then alphabetically, at most 20. Look here
/// before creating a new Author.
#[utoipa::path(
    get,
    operation_id = "search_authors",
    path = "/authors",
    tag = "authors",
    params(("q" = String, Query, description = "What the User has typed of a name")),
    responses(
        (status = 200, description = "The suggested Authors", body = Vec<AuthorRef>),
        (status = 422, description = "`q` is blank", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn search(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(typed): Query<typeahead::Typed>,
) -> Result<Json<Vec<AuthorRef>>, ApiError> {
    let key = typeahead::key(&state.db, &typed).await?;
    let found = typeahead::suggestions!(AuthorRef, "authors", key)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(found))
}

/// An Author and their Editions.
#[derive(Serialize, ToSchema)]
pub(crate) struct AuthorPage {
    id: Uuid,
    name: String,
    /// Their Open Library id, `OL…A`, when known.
    ol_author_id: Option<String>,
    /// Their Wikidata id, `Q…`, when known.
    wikidata_id: Option<String>,
    /// Shared Editions and your own manual ones, by publication year (unknown
    /// last), then title.
    editions: Vec<Edition>,
}

/// Get an Author.
///
/// The Author with every shared Edition that lists them, and your own manual
/// ones. Another User's manual Editions are never shown, to Admins either.
#[utoipa::path(
    get,
    operation_id = "get_author",
    path = "/authors/{id}",
    tag = "authors",
    params(("id" = Uuid, Path, description = "Author id")),
    responses(
        (status = 200, description = "The Author and their Editions", body = AuthorPage),
        (status = 404, description = "No such Author", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<AuthorId>,
) -> Result<Json<AuthorPage>, ApiError> {
    let author = sqlx::query!(
        "SELECT id, name, ol_author_id, wikidata_id FROM authors WHERE id = $1",
        id.get()
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let ids = sqlx::query_scalar!(
        "SELECT e.id FROM edition_authors l JOIN editions e ON e.id = l.edition_id
         WHERE l.author_id = $1 AND (e.created_by IS NULL OR e.created_by = $2)
         ORDER BY e.publication_year NULLS LAST, match_key(e.title), e.title, e.id",
        author.id,
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    let mut found = editions::by_ids(&state.db, &ids).await?;
    Ok(Json(AuthorPage {
        id: author.id,
        name: author.name,
        ol_author_id: author.ol_author_id,
        wikidata_id: author.wikidata_id,
        editions: ids.iter().filter_map(|id| found.remove(id)).collect(),
    }))
}
