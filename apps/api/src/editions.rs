//! Editions: a specific published version of a book.
//!
//! Shared Editions (from a provider, later) are visible to every User and only
//! an Admin can correct them. Manual Editions belong to the User who created
//! them; nobody else can see or use them, and their ISBN lives in
//! `manual_isbn13` so it never occupies the shared ISBN slot.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser, sessions::internal},
    error::ApiError,
    openapi::Problem,
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Physical,
    Ebook,
    Audio,
}

impl Format {
    pub fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "physical" => Ok(Self::Physical),
            "ebook" => Ok(Self::Ebook),
            "audio" => Ok(Self::Audio),
            other => Err(ApiError::Internal(format!("edition format {other:?}"))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Physical => "physical",
            Self::Ebook => "ebook",
            Self::Audio => "audio",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    OpenLibrary,
    Google,
    Manual,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenLibrary => "open_library",
            Self::Google => "google",
            Self::Manual => "manual",
        }
    }

    pub fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "open_library" => Ok(Self::OpenLibrary),
            "google" => Ok(Self::Google),
            "manual" => Ok(Self::Manual),
            other => Err(ApiError::Internal(format!("edition source {other:?}"))),
        }
    }
}

/// An Edition's descriptive metadata.
#[derive(Debug, Serialize, ToSchema)]
pub struct Edition {
    id: Uuid,
    title: String,
    authors: Vec<String>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code.
    language: Option<String>,
    format: Format,
    /// The ISBN-13: the shared one, or a manual Edition's own.
    isbn13: Option<String>,
    source: Source,
    /// True when only its creator can see it.
    is_manual: bool,
    /// An Admin corrected this shared Edition; refreshes must keep it.
    admin_locked: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    fetched_at: Option<OffsetDateTime>,
}

/// Columns of an Edition row, in the order [`Edition::from_row`] expects.
pub struct EditionRow {
    pub id: Uuid,
    pub title: String,
    pub authors: Vec<String>,
    pub cover_url: Option<String>,
    pub publication_year: Option<i32>,
    pub language: Option<String>,
    pub format: String,
    pub isbn13: Option<String>,
    pub manual_isbn13: Option<String>,
    pub source: String,
    pub fetched_at: Option<OffsetDateTime>,
    pub admin_locked: bool,
}

impl Edition {
    pub fn source(&self) -> Source {
        self.source
    }

    pub fn from_row(r: EditionRow) -> Result<Self, ApiError> {
        let source = Source::parse(&r.source)?;
        Ok(Self {
            id: r.id,
            title: r.title,
            authors: r.authors,
            cover_url: r.cover_url,
            publication_year: r.publication_year,
            language: r.language,
            format: Format::parse(&r.format)?,
            isbn13: r.isbn13.or(r.manual_isbn13),
            source,
            is_manual: source == Source::Manual,
            admin_locked: r.admin_locked,
            fetched_at: r.fetched_at,
        })
    }
}

/// Whether `s` is a well-formed ISBN-13: 978 or 979 prefix and a valid check
/// digit. ISBN-10 is not accepted here.
pub fn is_valid_isbn13(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if s.len() != 13 || digits.len() != 13 || !s.starts_with("97") || !matches!(digits[2], 8 | 9) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { *d } else { d * 3 })
        .sum();
    sum.is_multiple_of(10)
}

/// Normalise scanned or typed input to an ISBN-13: hyphens and spaces are
/// dropped, a valid ISBN-10 is converted, and only 978/979 ISBN-13s pass.
pub fn normalize_isbn(input: &str) -> Option<String> {
    let s: String = input
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .collect();
    match s.len() {
        13 if is_valid_isbn13(&s) => Some(s),
        10 => isbn10_to_13(&s),
        _ => None,
    }
}

fn isbn10_to_13(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if !b[..9].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let check = match b[9] {
        b'X' | b'x' => 10,
        d if d.is_ascii_digit() => u32::from(d - b'0'),
        _ => return None,
    };
    let sum: u32 = b[..9]
        .iter()
        .enumerate()
        .map(|(i, d)| u32::from(d - b'0') * (10 - i as u32))
        .sum::<u32>()
        + check;
    if !sum.is_multiple_of(11) {
        return None;
    }
    let body = format!("978{}", &s[..9]);
    let total: u32 = body
        .bytes()
        .enumerate()
        .map(|(i, d)| u32::from(d - b'0') * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    Some(format!("{body}{}", (10 - total % 10) % 10))
}

const MAX_COVER_URL_LEN: usize = 2048;

/// Cover URLs are stored and rendered as-is, so only absolute https URLs of
/// reasonable length are accepted.
fn validate_cover_url(url: Option<&str>) -> Result<(), ApiError> {
    let Some(url) = url else { return Ok(()) };
    let ok = url.len() <= MAX_COVER_URL_LEN
        && url::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some());
    if ok {
        Ok(())
    } else {
        Err(ApiError::Validation(
            "cover_url must be an https URL of at most 2048 characters".into(),
        ))
    }
}

fn validate_fields(
    authors: &[String],
    cover_url: Option<&str>,
    year: Option<i32>,
    language: Option<&str>,
    isbn13: Option<&str>,
) -> Result<(), ApiError> {
    validate_cover_url(cover_url)?;
    if authors.iter().any(|a| a.trim().is_empty()) {
        return Err(ApiError::Validation("authors must not be blank".into()));
    }
    if year.is_some_and(|y| !(1..=9999).contains(&y)) {
        return Err(ApiError::Validation(
            "publication_year must be 1 to 9999".into(),
        ));
    }
    if language.is_some_and(|l| l.len() != 3 || !l.bytes().all(|b| b.is_ascii_lowercase())) {
        return Err(ApiError::Validation(
            "language must be a 3-letter lowercase code".into(),
        ));
    }
    if isbn13.is_some_and(|i| !is_valid_isbn13(i)) {
        return Err(ApiError::Validation(
            "isbn13 must be a valid ISBN-13 starting 978 or 979, digits only".into(),
        ));
    }
    Ok(())
}

/// A manual Edition, private to you.
#[derive(Deserialize, ToSchema)]
pub struct CreateManualEdition {
    title: String,
    #[serde(default)]
    authors: Vec<String>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code, e.g. `eng`.
    language: Option<String>,
    format: Format,
    /// Optional ISBN-13 you know; kept apart from the shared catalogue.
    isbn13: Option<String>,
}

/// Create a manual Edition.
///
/// For ebooks, audiobooks and books no provider knows. Only you can see and
/// use it. A given ISBN-13 is stored on the manual Edition only and never
/// blocks anyone else's lookup of that ISBN.
#[utoipa::path(
    post,
    path = "/editions",
    tag = "editions",
    security(("bearer" = []), ("cookie" = [])),
    request_body = CreateManualEdition,
    responses(
        (status = 201, description = "The new manual Edition", body = Edition),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid title, year, language or ISBN-13", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn create_manual(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<CreateManualEdition>,
) -> Result<(StatusCode, Json<Edition>), ApiError> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(ApiError::Validation("title must not be empty".into()));
    }
    validate_fields(
        &input.authors,
        input.cover_url.as_deref(),
        input.publication_year,
        input.language.as_deref(),
        input.isbn13.as_deref(),
    )?;
    let id = Uuid::now_v7();
    let now = state.clock.now();
    let row = sqlx::query_as!(
        EditionRow,
        r#"INSERT INTO editions
             (id, title, authors, cover_url, publication_year, language, format,
              manual_isbn13, source, created_by, created_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'manual', $9, $10)
           RETURNING id, title, authors, cover_url, publication_year, language,
                     format, isbn13, manual_isbn13, source, fetched_at, admin_locked"#,
        id,
        title,
        &input.authors,
        input.cover_url,
        input.publication_year,
        input.language,
        input.format.as_str(),
        input.isbn13,
        user.id,
        now,
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    Ok((StatusCode::CREATED, Json(Edition::from_row(row)?)))
}

/// Fetch an Edition the viewer may see: any shared one, or their own manual
/// one. Anything else is absent, so the caller answers 404.
pub async fn visible(
    db: &sqlx::PgPool,
    viewer: Uuid,
    id: Uuid,
) -> Result<Option<Edition>, ApiError> {
    let row = sqlx::query_as!(
        EditionRow,
        r#"SELECT id, title, authors, cover_url, publication_year, language,
                  format, isbn13, manual_isbn13, source, fetched_at, admin_locked
           FROM editions
           WHERE id = $1 AND (created_by IS NULL OR created_by = $2)"#,
        id,
        viewer,
    )
    .fetch_optional(db)
    .await
    .map_err(internal)?;
    row.map(Edition::from_row).transpose()
}

/// Get an Edition.
///
/// Shared Editions and your own manual Editions. Another User's manual
/// Edition answers 404, for Admins too.
#[utoipa::path(
    get,
    path = "/editions/{id}",
    tag = "editions",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "The Edition", body = Edition),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Edition>, ApiError> {
    visible(&state.db, user.id, id)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// Distinguishes an absent field (outer `None`) from an explicit `null`.
pub(crate) fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// An Admin's correction. Absent fields stay; `null` clears the optional ones.
#[derive(Deserialize, ToSchema)]
pub struct CorrectEdition {
    /// Cannot be cleared: an explicit null is a 422.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    title: Option<Option<String>>,
    authors: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    cover_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<i32>)]
    publication_year: Option<Option<i32>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    language: Option<Option<String>>,
    format: Option<Format>,
}

/// Correct a shared Edition (Admin).
///
/// Fixes metadata for everyone and sets `admin_locked`, so a later refresh
/// keeps the correction. Users cannot edit shared Editions, and manual
/// Editions are not an Admin's to edit (404).
#[utoipa::path(
    patch,
    path = "/editions/{id}",
    tag = "editions",
    security(("bearer" = []), ("cookie" = [])),
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = CorrectEdition,
    responses(
        (status = 200, description = "The corrected Edition", body = Edition),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Not an Admin", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such shared Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid field", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn correct(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<CorrectEdition>,
) -> Result<Json<Edition>, ApiError> {
    let title = match &input.title {
        None => None,
        Some(None) => return Err(ApiError::Validation("title cannot be cleared".into())),
        Some(Some(t)) => Some(t.trim()),
    };
    if title == Some("") {
        return Err(ApiError::Validation("title must not be empty".into()));
    }
    validate_fields(
        input.authors.as_deref().unwrap_or_default(),
        input.cover_url.as_ref().and_then(|c| c.as_deref()),
        input.publication_year.flatten(),
        input.language.as_ref().and_then(|l| l.as_deref()),
        None,
    )?;
    let row = sqlx::query_as!(
        EditionRow,
        r#"UPDATE editions SET
               title = COALESCE($2, title),
               authors = COALESCE($3, authors),
               cover_url = CASE WHEN $4 THEN $5 ELSE cover_url END,
               publication_year = CASE WHEN $6 THEN $7 ELSE publication_year END,
               language = CASE WHEN $8 THEN $9 ELSE language END,
               format = COALESCE($10, format),
               admin_locked = true,
               updated_at = $11
           WHERE id = $1 AND created_by IS NULL
           RETURNING id, title, authors, cover_url, publication_year, language,
                     format, isbn13, manual_isbn13, source, fetched_at, admin_locked"#,
        id,
        title,
        input.authors.as_deref(),
        input.cover_url.is_some(),
        input.cover_url.flatten(),
        input.publication_year.is_some(),
        input.publication_year.flatten(),
        input.language.is_some(),
        input.language.flatten(),
        input.format.map(Format::as_str),
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(Edition::from_row(row)?))
}

#[cfg(test)]
mod isbn_tests {
    use super::*;

    #[test]
    fn isbn13_passes_through_and_isbn10_is_converted() {
        assert_eq!(
            normalize_isbn("9780140328721").as_deref(),
            Some("9780140328721")
        );
        assert_eq!(
            normalize_isbn("0-14-032872-6").as_deref(),
            Some("9780140328721")
        );
        assert_eq!(
            normalize_isbn("0140328726").as_deref(),
            Some("9780140328721")
        );
        // Check digit X (10): 080442957X is a valid ISBN-10.
        assert_eq!(
            normalize_isbn("080442957X").as_deref(),
            Some("9780804429573")
        );
        assert_eq!(
            normalize_isbn("080442957x").as_deref(),
            Some("9780804429573")
        );
    }

    #[test]
    fn bad_isbns_are_refused() {
        for bad in [
            "",
            "9780140328722", // bad ISBN-13 check digit
            "0140328727",    // bad ISBN-10 check digit
            "9770140328720", // 977 prefix (ISSN), valid checksum or not
            "97801403287",   // wrong length
            "978014032872X", // X only valid in ISBN-10
            "abcdefghij",
            "01403287２6", // non-ASCII digit
        ] {
            assert_eq!(normalize_isbn(bad), None, "{bad:?}");
        }
    }
}
