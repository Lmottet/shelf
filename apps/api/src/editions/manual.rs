//! A manual Edition's life, all of it its creator's: created, edited, its
//! Authors set, and deleted while no Library Item uses it. To anyone else it
//! is a 404 on every one of these, Admins included. Its Length has the route
//! shared Editions have too.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use super::{
    ChapterCount, CoverUrl, DurationMinutes, Edition, Format, Isbn13, Language, PageCount, Title,
    Year, cover_url, field, language, stored, title_rule, year,
};
use crate::{
    auth::AuthUser,
    authors::links::{self, AuthorInput},
    error::{ApiError, Problem, on_constraint},
    extract::{Json, Patch, Path},
    ids::EditionId,
    state::AppState,
};

/// A manual Edition, private to you.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateManualEdition {
    /// At most 500 characters.
    title: String,
    /// In the order the book lists them; a repeated Author keeps their first
    /// place. At most 50, and a typed name is at most 500 characters.
    #[serde(default)]
    #[schema(max_items = 50)]
    authors: Vec<AuthorInput>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code, e.g. `eng`.
    language: Option<String>,
    format: Format,
    /// The Length in pages, if you know it.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    page_count: Option<PageCount>,
    /// The Length in chapters.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 10_000)]
    chapter_count: Option<ChapterCount>,
    /// The Length in minutes of audio at 1x speed.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    duration_minutes: Option<DurationMinutes>,
    /// Optional ISBN you know, as ISBN-13 or ISBN-10 (hyphens allowed); stored
    /// as ISBN-13, kept apart from the shared catalogue.
    isbn13: Option<String>,
}

/// Create a manual Edition.
///
/// For ebooks, audiobooks and books no provider knows. Only you can find and
/// add it; other Users see it only inside your Library when that is visible,
/// and never its ISBN. A given ISBN-13 is stored on the manual Edition only and never
/// blocks anyone else's lookup of that ISBN.
#[utoipa::path(
    post,
    operation_id = "create_edition",
    path = "/editions",
    tag = "editions",
    request_body = CreateManualEdition,
    responses(
        (status = 201, description = "The new manual Edition", body = Edition),
        (status = 422, description = "Invalid title, year, language, ISBN-13 or Length, more than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_manual(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<CreateManualEdition>,
) -> Result<(StatusCode, Json<Edition>), ApiError> {
    let title = Title::parse(&input.title).ok_or_else(|| ApiError::Validation(title_rule()))?;
    let cover_url = cover_url(input.cover_url.as_deref())?;
    let publication_year = year(input.publication_year)?;
    let language = language(input.language.as_deref())?;
    let isbn13 = field(
        input.isbn13.as_deref(),
        Isbn13::parse,
        &format!("isbn13 must be {}", Isbn13::EXPECTED),
    )?;
    let id = EditionId::new();
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    sqlx::query!(
        "INSERT INTO editions
             (id, title, cover_url, publication_year, language, format,
              manual_isbn13, source, created_by, created_at,
              page_count, chapter_count, duration_minutes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'manual', $8, $9, $10, $11, $12)",
        id.get(),
        title as Title,
        cover_url as Option<CoverUrl>,
        publication_year as Option<Year>,
        language as Option<Language>,
        input.format as Format,
        isbn13 as Option<Isbn13>,
        user.id.get(),
        now,
        input.page_count.map(|v| v.0),
        input.chapter_count.map(|v| v.0),
        input.duration_minutes.map(|v| v.0),
    )
    .execute(&mut *tx)
    .await?;
    links::set_as_given(&mut tx, id, &input.authors, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(edition)))
}

/// Your changes to your manual Edition. Absent fields stay; `null` clears the
/// optional ones.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ManualEditionChanges {
    /// At most 500 characters. Cannot be cleared: an explicit null is a 422.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    title: Patch<String>,
    /// Cannot be cleared: an explicit null is a 422.
    #[serde(default)]
    #[schema(value_type = Option<Format>)]
    format: Patch<Format>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    cover_url: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    publication_year: Patch<i32>,
    /// 3-letter language code, e.g. `eng`.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    language: Patch<String>,
    /// ISBN-13 or ISBN-10 (hyphens allowed); stored as ISBN-13.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    isbn13: Patch<String>,
}

/// Edit your manual Edition.
///
/// Its Authors and Length have their own routes. Only for your own manual
/// Editions.
#[utoipa::path(
    patch,
    operation_id = "update_manual_edition",
    path = "/me/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = ManualEditionChanges,
    responses(
        (status = 200, description = "The Edition as it now is", body = Edition),
        (status = 404, description = "No such Edition, or not your own manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid title, year, language or ISBN, or a null title or format", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<ManualEditionChanges>,
) -> Result<Json<Edition>, ApiError> {
    let new_title = field(
        input.title.required("title")?.as_deref(),
        Title::parse,
        &title_rule(),
    )?;
    let new_format = input.format.required("format")?;
    let new_cover = cover_url(input.cover_url.as_value().map(String::as_str))?;
    let new_year = year(input.publication_year.as_value().copied())?;
    let new_language = language(input.language.as_value().map(String::as_str))?;
    let new_isbn = field(
        input.isbn13.as_value().map(String::as_str),
        Isbn13::parse,
        &format!("isbn13 must be {}", Isbn13::EXPECTED),
    )?;
    let mut tx = state.db.begin().await?;
    let done = sqlx::query!(
        "UPDATE editions SET
             title = COALESCE($3, title),
             format = COALESCE($4, format),
             cover_url = CASE WHEN $5 THEN $6 ELSE cover_url END,
             publication_year = CASE WHEN $7 THEN $8 ELSE publication_year END,
             language = CASE WHEN $9 THEN $10 ELSE language END,
             manual_isbn13 = CASE WHEN $11 THEN $12 ELSE manual_isbn13 END,
             updated_at = $13
         WHERE id = $1 AND created_by = $2",
        id.get(),
        user.id.get(),
        new_title as Option<Title>,
        new_format as Option<Format>,
        input.cover_url.is_given(),
        new_cover as Option<CoverUrl>,
        input.publication_year.is_given(),
        new_year as Option<Year>,
        input.language.is_given(),
        new_language as Option<Language>,
        input.isbn13.is_given(),
        new_isbn as Option<Isbn13>,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(edition))
}

/// The Authors of a manual Edition.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditionAuthors {
    /// All of them, in the order the book lists them; a repeated Author keeps
    /// their first place. At most 50.
    #[schema(max_items = 50)]
    authors: Vec<AuthorInput>,
}

/// Set the Authors of your manual Edition.
///
/// Replaces them all. Only for your own manual Editions: the Authors of a
/// shared Edition change through the Admin correction.
#[utoipa::path(
    put,
    operation_id = "set_edition_authors",
    path = "/editions/{id}/authors",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = EditionAuthors,
    responses(
        (status = 200, description = "The Edition with its new Authors", body = Edition),
        (status = 404, description = "No such Edition, or not your own manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "More than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set_authors(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<EditionAuthors>,
) -> Result<Json<Edition>, ApiError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    let done = sqlx::query!(
        "UPDATE editions SET updated_at = $3 WHERE id = $1 AND created_by = $2",
        id.get(),
        user.id.get(),
        now,
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    links::set_as_given(&mut tx, id, &input.authors, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(edition))
}

/// Delete your manual Edition.
///
/// Only while no Library Item uses it, your Wishlist included: remove those
/// first. Its Authors and Series memberships go with it.
#[utoipa::path(
    delete,
    operation_id = "delete_manual_edition",
    path = "/me/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "No such Edition, or not your own manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A Library Item uses it (`edition_in_use`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    // The cascade takes its Author links.
    links::lock(&mut tx).await?;
    // The database refuses while an item uses it, one added this instant too.
    let done = sqlx::query!(
        "DELETE FROM editions WHERE id = $1 AND created_by = $2",
        id.get(),
        user.id.get(),
    )
    .execute(&mut *tx)
    .await
    .map_err(on_constraint(
        "library_items_edition_id_fkey",
        ApiError::EditionInUse,
    ))?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
