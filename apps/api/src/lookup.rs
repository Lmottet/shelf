//! ISBN lookup: turn a scanned ISBN into an Edition without touching anyone's
//! Library. Adding the Edition to a Library is a separate, explicit call.
//!
//! Order: shared Edition, the User's own manual Edition, the miss table, then
//! the providers under one overall deadline.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use time::Duration;
use utoipa::ToSchema;

use crate::{
    auth::{AuthUser, sessions::internal},
    editions::{Edition, EditionRow, Format, Source, normalize_isbn},
    error::ApiError,
    extract::Json,
    openapi::Problem,
    providers::{Candidate, Outcome},
    state::AppState,
};

/// How long a recorded miss keeps providers from being asked again.
const MISS_TTL: Duration = Duration::days(7);

#[derive(Deserialize, ToSchema)]
pub struct LookupRequest {
    /// An ISBN-13 (978/979) or ISBN-10; hyphens and spaces are ignored.
    isbn: String,
    /// "Try again": ask the providers even if the ISBN was recently missed.
    #[serde(default)]
    bypass_miss_cache: bool,
}

/// Metadata Google Books returned for an ISBN, not yet an Edition.
#[derive(Serialize, ToSchema)]
pub struct CandidateView {
    source: Source,
    isbn13: String,
    title: String,
    authors: Vec<String>,
    /// https cover URL; stored only if the User confirms.
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code.
    language: Option<String>,
    format: Format,
}

/// The outcome of a lookup. Always a 200; check `status`.
#[derive(Serialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LookupResult {
    /// The Edition and where it came from.
    Found { edition: Edition, source: Source },
    /// Google Books knows it. Show it to the User; nothing is saved until they
    /// confirm with `POST /editions/lookup/confirm`.
    Candidate { candidate: CandidateView },
    /// No source knows this ISBN. Offer a manual Edition.
    NotFound,
    /// A provider failed or was too slow; the ISBN may still exist. Try again later.
    Unavailable,
}

/// Look up an ISBN.
///
/// Checks the shared Editions, then your own manual Edition, then the 7-day
/// miss cache, then the providers, all within about 8 seconds. A hit from a
/// provider is saved as a shared Edition for everyone. Never changes your
/// Library: adding the Edition is a separate step. Rate limited per User.
#[utoipa::path(
    post,
    path = "/editions/lookup",
    tag = "editions",
    security(("bearer" = []), ("cookie" = [])),
    request_body = LookupRequest,
    responses(
        (status = 200, description = "found, not_found or unavailable", body = LookupResult),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not a valid ISBN-10 or ISBN-13 (978/979)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many lookups; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn lookup(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<LookupRequest>,
) -> Result<Json<LookupResult>, ApiError> {
    state
        .lookup_limiter
        .check(&user.id.to_string())
        .map_err(|wait| ApiError::RateLimited {
            retry_after_secs: wait.as_secs().max(1),
        })?;
    let isbn = normalize_isbn(&input.isbn).ok_or_else(|| {
        ApiError::Validation("isbn must be a valid ISBN-13 (978 or 979) or ISBN-10".into())
    })?;
    let now = state.clock.now();

    if let Some(edition) = shared_by_isbn(&state, &isbn).await? {
        return Ok(found(edition));
    }
    if let Some(edition) = manual_by_isbn(&state, user.id, &isbn).await? {
        return Ok(found(edition));
    }
    if !input.bypass_miss_cache && recently_missed(&state, &isbn, now - MISS_TTL).await? {
        return Ok(Json(LookupResult::NotFound));
    }

    if let Some(candidate) = state.google_cache.get(&isbn, now) {
        return Ok(Json(LookupResult::Candidate {
            candidate: view(&isbn, candidate),
        }));
    }

    let outcome = tokio::time::timeout(
        state.config.isbn_lookup_deadline,
        state.providers.find(&isbn),
    )
    .await
    .unwrap_or(Outcome::Unavailable);

    match outcome {
        Outcome::Found(candidate) => {
            let edition = save_shared(&state, &isbn, &candidate).await?;
            forget_miss(&state, &isbn).await?;
            Ok(found(edition))
        }
        Outcome::FoundTransient(candidate, ttl) => {
            state
                .google_cache
                .put(&isbn, candidate.clone(), ttl, state.clock.now());
            forget_miss(&state, &isbn).await?;
            Ok(Json(LookupResult::Candidate {
                candidate: view(&isbn, candidate),
            }))
        }
        Outcome::NotFound => {
            sqlx::query!(
                "INSERT INTO isbn_lookup_miss (isbn13, missed_at) VALUES ($1, $2)
                 ON CONFLICT (isbn13) DO UPDATE SET missed_at = EXCLUDED.missed_at",
                isbn,
                now,
            )
            .execute(&state.db)
            .await
            .map_err(internal)?;
            Ok(Json(LookupResult::NotFound))
        }
        Outcome::Unavailable => Ok(Json(LookupResult::Unavailable)),
    }
}

fn found(edition: Edition) -> Json<LookupResult> {
    let source = edition.source();
    Json(LookupResult::Found { edition, source })
}

async fn shared_by_isbn(state: &AppState, isbn: &str) -> Result<Option<Edition>, ApiError> {
    let row = sqlx::query_as!(
        EditionRow,
        r#"SELECT id, title, authors, cover_url, publication_year, language,
                  format, isbn13, manual_isbn13, source, fetched_at, admin_locked
           FROM editions
           WHERE isbn13 = $1 AND created_by IS NULL"#,
        isbn,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    row.map(Edition::from_row).transpose()
}

async fn manual_by_isbn(
    state: &AppState,
    user: uuid::Uuid,
    isbn: &str,
) -> Result<Option<Edition>, ApiError> {
    let row = sqlx::query_as!(
        EditionRow,
        r#"SELECT id, title, authors, cover_url, publication_year, language,
                  format, isbn13, manual_isbn13, source, fetched_at, admin_locked
           FROM editions
           WHERE manual_isbn13 = $1 AND created_by = $2
           ORDER BY created_at DESC
           LIMIT 1"#,
        isbn,
        user,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    row.map(Edition::from_row).transpose()
}

async fn recently_missed(
    state: &AppState,
    isbn: &str,
    since: time::OffsetDateTime,
) -> Result<bool, ApiError> {
    let row = sqlx::query_scalar!(
        r#"SELECT true AS "hit!" FROM isbn_lookup_miss WHERE isbn13 = $1 AND missed_at > $2"#,
        isbn,
        since,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

/// Insert-or-ignore then re-read, so simultaneous scans of a new ISBN both
/// succeed and share one row. An existing row (possibly Admin-locked) wins.
async fn save_shared(state: &AppState, isbn: &str, c: &Candidate) -> Result<Edition, ApiError> {
    let now = state.clock.now();
    sqlx::query!(
        r#"INSERT INTO editions
             (id, title, authors, cover_url, publication_year, language, format,
              isbn13, source, fetched_at, created_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)
           ON CONFLICT (isbn13) DO NOTHING"#,
        uuid::Uuid::now_v7(),
        c.title,
        &c.authors,
        c.cover_url,
        c.publication_year,
        c.language,
        c.format.as_str(),
        isbn,
        c.source.as_str(),
        now,
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;
    shared_by_isbn(state, isbn)
        .await?
        .ok_or_else(|| ApiError::Internal("shared edition missing after upsert".into()))
}

fn view(isbn: &str, c: Candidate) -> CandidateView {
    CandidateView {
        source: c.source,
        isbn13: isbn.to_string(),
        title: c.title,
        authors: c.authors,
        cover_url: c.cover_url,
        publication_year: c.publication_year,
        language: c.language,
        format: c.format,
    }
}

async fn forget_miss(state: &AppState, isbn: &str) -> Result<(), ApiError> {
    sqlx::query!("DELETE FROM isbn_lookup_miss WHERE isbn13 = $1", isbn)
        .execute(&state.db)
        .await
        .map_err(internal)?;
    Ok(())
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRequest {
    /// The ISBN of a `candidate` this User was shown. Nothing else is accepted:
    /// the Edition's fields always come from the provider, never the client.
    isbn: String,
}

/// Confirm a Google Books candidate.
///
/// Saves the candidate shown by a lookup as a shared Edition (source `google`)
/// using the copy held on the server, or asks Google again if that copy has
/// expired (about 10 minutes). If a shared Edition for the ISBN already
/// exists, it is returned unchanged. Never changes your Library. Rate limited
/// per User with lookups.
#[utoipa::path(
    post,
    path = "/editions/lookup/confirm",
    tag = "editions",
    security(("bearer" = []), ("cookie" = [])),
    request_body = ConfirmRequest,
    responses(
        (status = 200, description = "The shared Edition", body = Edition),
        (status = 401, description = "Not signed in", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Google no longer knows this ISBN", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not a valid ISBN-10 or ISBN-13 (978/979), or unexpected fields", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many lookups; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Google could not be reached to re-check; try again", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Unexpected failure", body = Problem, content_type = "application/problem+json"),
    )
)]
pub async fn confirm(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<ConfirmRequest>,
) -> Result<Json<Edition>, ApiError> {
    state
        .lookup_limiter
        .check(&user.id.to_string())
        .map_err(|wait| ApiError::RateLimited {
            retry_after_secs: wait.as_secs().max(1),
        })?;
    let isbn = normalize_isbn(&input.isbn).ok_or_else(|| {
        ApiError::Validation("isbn must be a valid ISBN-13 (978 or 979) or ISBN-10".into())
    })?;

    if let Some(edition) = shared_by_isbn(&state, &isbn).await? {
        state.google_cache.remove(&isbn);
        return Ok(Json(edition));
    }
    let candidate = match state.google_cache.get(&isbn, state.clock.now()) {
        Some(c) => c,
        None => match tokio::time::timeout(
            state.config.isbn_lookup_deadline,
            state.providers.find_google(&isbn),
        )
        .await
        .unwrap_or(Outcome::Unavailable)
        {
            Outcome::FoundTransient(c, _) | Outcome::Found(c) => c,
            Outcome::NotFound => return Err(ApiError::NotFound),
            Outcome::Unavailable => {
                return Err(ApiError::Upstream("Google Books is unavailable".into()));
            }
        },
    };
    let edition = save_shared(&state, &isbn, &candidate).await?;
    state.google_cache.remove(&isbn);
    forget_miss(&state, &isbn).await?;
    Ok(Json(edition))
}
