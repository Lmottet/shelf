//! `POST /editions/lookup` and its confirm step.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{Candidate, Resolved};
use crate::{
    auth::AuthUser,
    authors::links::AuthorIdentity,
    editions::{CoverUrl, Edition, Format, Language, Source, Year},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::EditionId,
    isbn::Isbn13,
    state::AppState,
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct LookupRequest {
    /// An ISBN-13 (978/979) or ISBN-10; hyphens and spaces are ignored.
    isbn: String,
    /// "Try again": ask the providers even if the ISBN was recently missed.
    #[serde(default)]
    bypass_miss_cache: bool,
}

/// Metadata Google Books returned for an ISBN, not yet an Edition.
#[derive(Serialize, ToSchema)]
pub(crate) struct CandidateView {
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
pub(crate) enum LookupResult {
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
/// Checks the shared Editions, then the 7-day
/// miss cache, then the providers, all within about 8 seconds. A hit from a
/// provider is saved as a shared Edition for everyone. Never changes your
/// Library: adding the Edition is a separate step.
///
/// Repeating a lookup of the same ISBN is safe, for instance when the answer
/// was lost. One that found an Edition is answered with that same Edition,
/// without asking the providers again.
///
/// Rate limited per User, repeats included: on a 429, wait the seconds given
/// in `Retry-After` before trying again.
#[utoipa::path(
    post,
    operation_id = "lookup_isbn",
    path = "/editions/lookup",
    tag = "editions",
    request_body = LookupRequest,
    responses(
        (status = 200, description = "found, not_found or unavailable", body = LookupResult),
        (status = 422, description = "Not a valid ISBN-10 or ISBN-13 (978/979)", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many lookups; see Retry-After", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn lookup(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<LookupRequest>,
) -> Result<Json<LookupResult>, ApiError> {
    let resolved = state
        .isbn_lookup
        .resolve(user.id, &input.isbn, input.bypass_miss_cache)
        .await?;
    Ok(Json(match resolved {
        Resolved::Found(edition) => LookupResult::Found {
            source: edition.source(),
            edition,
        },
        Resolved::NeedsConfirm(isbn13, candidate) => LookupResult::Candidate {
            candidate: view(&isbn13, candidate),
        },
        Resolved::NotFound => LookupResult::NotFound,
        Resolved::Unavailable => LookupResult::Unavailable,
    }))
}

fn view(isbn13: &Isbn13, c: Candidate) -> CandidateView {
    CandidateView {
        source: c.source,
        isbn13: isbn13.to_string(),
        title: c.title.into_inner(),
        authors: c
            .authors
            .into_iter()
            .map(AuthorIdentity::into_name)
            .collect(),
        cover_url: c.cover_url.map(CoverUrl::into_inner),
        publication_year: c.publication_year.map(Year::get),
        language: c.language.map(Language::into_inner),
        format: c.format,
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConfirmRequest {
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
    operation_id = "confirm_lookup",
    path = "/editions/lookup/confirm",
    tag = "editions",
    request_body = ConfirmRequest,
    responses(
        (status = 200, description = "The shared Edition", body = Edition),
        (status = 404, description = "Google no longer knows this ISBN", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not a valid ISBN-10 or ISBN-13 (978/979), or unexpected fields", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many lookups; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Google could not be reached to re-check; try again", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn confirm(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<ConfirmRequest>,
) -> Result<Json<Edition>, ApiError> {
    let edition = state.isbn_lookup.confirm(user.id, &input.isbn).await?;
    Ok(Json(edition))
}

/// Find a cover for an imported Edition.
///
/// An Edition taken from an Audible export has none. This borrows the cover of
/// another Edition of the book, else asks Open Library, and keeps it only when
/// the title and an Author match. One that has a cover, was not imported or was
/// corrected by an Admin is answered as it is, as is one nothing matched: check
/// `cover_url`. Rate limited per User, apart from ISBN lookups: on a 429, wait
/// the seconds given in `Retry-After`.
#[utoipa::path(
    post,
    operation_id = "find_edition_cover",
    path = "/editions/{id}/cover",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "The Edition, with a cover if one was found", body = Edition),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Too many searches; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "Open Library could not be reached; try again", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn find_cover(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<Edition>, ApiError> {
    Ok(Json(state.isbn_lookup.find_cover(user.id, id).await?))
}
