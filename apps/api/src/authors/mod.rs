//! Authors: the people who wrote an Edition, shared by every Edition of theirs.

pub(crate) mod links;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use self::links::AuthorRef;
use crate::{
    auth::{AdminUser, AuthUser},
    blog,
    editions::{self, Edition},
    error::{self, ApiError, Problem},
    extract::{Json, Path, Query},
    ids::AuthorId,
    state::AppState,
    text::Name,
    typeahead::{self, Counted},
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
        (status = 200, description = "The suggested Authors", body = Vec<Counted>),
        (status = 422, description = "`q` is blank", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn search(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(typed): Query<typeahead::Typed>,
) -> Result<Json<Vec<Counted>>, ApiError> {
    let key = typeahead::key(&state.db, &typed).await?;
    let found = typeahead::suggestions!(Counted, "authors", "edition_authors", "author_id", key)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(found))
}

/// List likely duplicate Authors.
///
/// Those whose names differ only by case, accents, spaces and full stops, as
/// "J.K." and "J. K." do, each group by itself. Nothing is changed: an Admin
/// merges the ones that are the same person.
#[utoipa::path(
    get,
    operation_id = "list_lookalike_authors",
    path = "/authors/lookalikes",
    tag = "authors",
    responses(
        (status = 200, description = "The groups, by name", body = Vec<Vec<Counted>>),
    )
)]
pub(crate) async fn lookalikes(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Vec<Counted>>>, ApiError> {
    let rows = sqlx::query!(
        r#"WITH keyed AS (
             SELECT id, name, regexp_replace(match_key, '[ .]', '', 'g') AS key FROM authors
           )
           SELECT k.key AS "key!", k.id, k.name,
                  (SELECT count(*) FROM edition_authors ea WHERE ea.author_id = k.id)::int AS "books!"
           FROM keyed k
           WHERE k.key IN (SELECT key FROM keyed GROUP BY key HAVING count(*) > 1)
           ORDER BY k.key, k.name, k.id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(typeahead::grouped(rows.into_iter().map(|row| {
        let one = Counted {
            id: row.id,
            name: row.name,
            books: row.books,
        };
        (row.key, one)
    }))))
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
    /// By publication year (unknown
    /// last), then title.
    editions: Vec<Edition>,
}

/// Get an Author.
///
/// The Author with every Edition that lists them.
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
    _user: AuthUser,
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
    let linked = sqlx::query_scalar!(
        "SELECT edition_id FROM edition_authors WHERE author_id = $1",
        author.id,
    )
    .fetch_all(&state.db)
    .await?;
    let editions = editions::listed(
        &mut *state.db.acquire().await?,
        &linked,
        editions::Order::Year,
        None,
    )
    .await?;
    Ok(Json(AuthorPage {
        id: author.id,
        name: author.name,
        ol_author_id: author.ol_author_id,
        wikidata_id: author.wikidata_id,
        editions,
    }))
}

// ---- Admin care --------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenameAuthor {
    /// Not blank, at most 500 characters. Another Author may already have it.
    name: String,
}

/// Rename an Author (Admin).
///
/// The new name shows on every Edition that lists them.
#[utoipa::path(
    patch,
    operation_id = "rename_author",
    path = "/authors/{id}",
    tag = "authors",
    params(("id" = Uuid, Path, description = "Author id")),
    request_body = RenameAuthor,
    responses(
        (status = 200, description = "The renamed Author", body = AuthorRef),
        (status = 404, description = "No such Author", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The name is blank or over 500 characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn rename(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<AuthorId>,
    Json(input): Json<RenameAuthor>,
) -> Result<Json<AuthorRef>, ApiError> {
    let name = Name::typed(&input.name, "name")?;
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    let author = sqlx::query_as!(
        AuthorRef,
        "UPDATE authors SET name = $2, updated_at = $3 WHERE id = $1 RETURNING id, name",
        id.get(),
        name as Name,
        state.clock.now(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    tx.commit().await?;
    Ok(Json(author))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MergeAuthor {
    /// The Author who stays.
    #[schema(value_type = Uuid)]
    into: AuthorId,
}

/// Merge an Author into another (Admin).
///
/// Every Edition that lists this Author lists `into` instead; one that listed
/// both keeps `into` once, in the earlier place. `into` gets the Open Library
/// and Wikidata ids it lacks, and this Author is deleted.
#[utoipa::path(
    post,
    operation_id = "merge_author",
    path = "/authors/{id}/merge",
    tag = "authors",
    params(("id" = Uuid, Path, description = "The Author to merge away")),
    request_body = MergeAuthor,
    responses(
        (status = 200, description = "The Author who stays", body = AuthorRef),
        (status = 404, description = "No such Author, for either id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`into` is the Author being merged", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn merge(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<AuthorId>,
    Json(input): Json<MergeAuthor>,
) -> Result<Json<AuthorRef>, ApiError> {
    if input.into == id {
        return Err(ApiError::Validation("into must be another Author".into()));
    }
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    // Both held until commit, so that no Reference joins the merged Author and
    // goes with it. In id order, like a save of References holds them.
    let locked = sqlx::query_scalar!(
        "SELECT id FROM authors WHERE id IN ($1, $2) ORDER BY id FOR UPDATE",
        id.get(),
        input.into.get(),
    )
    .fetch_all(&mut *tx)
    .await?;
    if locked.len() != 2 {
        return Err(ApiError::NotFound);
    }
    // Here and not in `links`, which `editions` and so `blog` build on.
    blog::references::repoint(&mut tx, id.get(), input.into.get()).await?;
    let survivor = links::merge(&mut tx, id, input.into, state.clock.now()).await?;
    tx.commit().await?;
    Ok(Json(survivor))
}

/// Delete an Author (Admin).
///
/// Only an Author no Edition lists: merge them, or correct the Editions first.
#[utoipa::path(
    delete,
    operation_id = "delete_author",
    path = "/authors/{id}",
    tag = "authors",
    params(("id" = Uuid, Path, description = "Author id")),
    responses(
        (status = 204, description = "The Author is gone"),
        (status = 404, description = "No such Author", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "An Edition still lists them (`author_listed`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<AuthorId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    // So that no write is left linking the Author it has just matched.
    links::lock(&mut tx).await?;
    sqlx::query!("SELECT id FROM authors WHERE id = $1 FOR UPDATE", id.get())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
    // Before the cascade takes their References.
    blog::references::lock_posts(&mut tx, id.get()).await?;
    sqlx::query!("DELETE FROM authors WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await
        .map_err(error::on_constraint(
            "edition_authors_author_id_fkey",
            ApiError::AuthorListed,
        ))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
