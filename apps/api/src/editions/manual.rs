//! Typing in a manual Edition. Once made it is like any other one.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use super::{
    ChapterCount, CoverUrl, DurationMinutes, Edition, Format, ISBN_KEY, ISBN_TAKEN, Isbn13,
    Language, PageCount, Title, Year, cover_url, field, language, stored, title_rule, year,
};
use crate::{
    auth::AuthUser,
    authors::links::{self, AuthorInput},
    error::{ApiError, Problem, taken},
    extract::Json,
    ids::EditionId,
    state::AppState,
};

/// A manual Edition.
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
    /// as ISBN-13.
    isbn13: Option<String>,
}

/// Create a manual Edition.
///
/// For ebooks, audiobooks and books no provider knows. Everyone can find and
/// add it.
#[utoipa::path(
    post,
    operation_id = "create_edition",
    path = "/editions",
    tag = "editions",
    request_body = CreateManualEdition,
    responses(
        (status = 201, description = "The new manual Edition", body = Edition),
        (status = 409, description = "Another Edition has this ISBN", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid title, year, language, ISBN-13 or Length, more than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_manual(
    _user: AuthUser,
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
              isbn13, source, created_at,
              page_count, chapter_count, duration_minutes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'manual', $8, $9, $10, $11)",
        id.get(),
        title as Title,
        cover_url as Option<CoverUrl>,
        publication_year as Option<Year>,
        language as Option<Language>,
        input.format as Format,
        isbn13 as Option<Isbn13>,
        now,
        input.page_count.map(|v| v.0),
        input.chapter_count.map(|v| v.0),
        input.duration_minutes.map(|v| v.0),
    )
    .execute(&mut *tx)
    .await
    .map_err(taken(ISBN_KEY, ISBN_TAKEN))?;
    links::set_as_given(&mut tx, id, &input.authors, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(edition)))
}
