//! The audio Edition of an ASIN, Audible's identifier of a recording. Users
//! send it from their own Audible data export; nothing asks Audible.
//!
//! An Edition made here is a manual one. One that exists is the Users' to
//! curate: it only takes the ASIN and the Length it lacks.

use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{DurationMinutes, Edition, Language, Title, by_id, language, stored, title_rule};
use crate::{
    auth::AuthUser,
    authors::links::{self, AuthorIdentity},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::EditionId,
    series::seed::{self, SeriesSeed},
    state::AppState,
    text::Name,
};

const MAX_SERIES: usize = 10;

/// Ten capitals or digits. Some are the ISBN-10 of the recording.
struct Asin(String);

impl Asin {
    fn parse(raw: &str) -> Result<Self, ApiError> {
        let ok = raw.len() == 10
            && raw
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase());
        ok.then(|| Self(raw.to_string()))
            .ok_or_else(|| ApiError::Validation("asin must be 10 capital letters or digits".into()))
    }
}

/// A recording as an Audible export describes it.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AudibleEdition {
    /// At most 500 characters.
    title: String,
    /// Names, in order. An Author who has one of them is reused. At most 50.
    #[serde(default)]
    #[schema(max_items = 50)]
    authors: Vec<String>,
    /// 3-letter language code, e.g. `eng`.
    language: Option<String>,
    /// The Length in minutes of audio at 1x speed.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    duration_minutes: Option<DurationMinutes>,
    /// The Series of a new Edition. At most 10.
    #[serde(default)]
    #[schema(max_items = 10)]
    series: Vec<AudibleSeries>,
    /// An existing audio Edition that is this recording, in place of a new one.
    edition_id: Option<Uuid>,
}

/// A Series the export puts the recording in.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AudibleSeries {
    /// A Series that has this name is reused.
    name: String,
    /// Where it sits, as printed: a number is the position.
    position: Option<String>,
}

/// Find the Edition of an ASIN.
///
/// The one made or accepted for that recording, whoever did it.
#[utoipa::path(
    get,
    operation_id = "get_edition_by_asin",
    path = "/editions/by-asin/{asin}",
    tag = "editions",
    params(("asin" = String, Path, description = "Audible's identifier of a recording")),
    responses(
        (status = 200, description = "The Edition", body = Edition),
        (status = 404, description = "No Edition has this ASIN", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an ASIN", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_by_asin(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(asin): Path<String>,
) -> Result<Json<Edition>, ApiError> {
    let asin = Asin::parse(&asin)?;
    let mut db = state.db.acquire().await?;
    let id = sqlx::query_scalar!("SELECT id FROM editions WHERE asin = $1", asin.0)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let edition = by_id(&mut db, id).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(edition))
}

/// Find or make the audio Edition of an ASIN.
///
/// An Edition that has the ASIN is answered, whatever else was sent. Else
/// `edition_id` names the audio Edition that is this recording, which takes the
/// ASIN if it has none. Else a manual Edition is made. An existing Edition only
/// takes the Length it lacks, so sending a request again is safe.
#[utoipa::path(
    put,
    operation_id = "put_edition_by_asin",
    path = "/editions/by-asin/{asin}",
    tag = "editions",
    params(("asin" = String, Path, description = "Audible's identifier of a recording")),
    request_body = AudibleEdition,
    responses(
        (status = 200, description = "The Edition that is this recording", body = Edition),
        (status = 201, description = "The new Edition", body = Edition),
        (status = 404, description = "No such `edition_id`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not an ASIN, an `edition_id` that is not audio, an invalid title, language or Length, more than 50 Authors or 10 Series, or a blank or over-long name", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn put_by_asin(
    user: AuthUser,
    State(state): State<AppState>,
    Path(asin): Path<String>,
    Json(input): Json<AudibleEdition>,
) -> Result<(StatusCode, Json<Edition>), ApiError> {
    let asin = Asin::parse(&asin)?;
    let title = Title::parse(&input.title).ok_or_else(|| ApiError::Validation(title_rule()))?;
    let language = language(input.language.as_deref())?;
    let minutes = input.duration_minutes.map(|v| v.0);
    if input.authors.len() > crate::limits::EDITION_AUTHORS || input.series.len() > MAX_SERIES {
        return Err(ApiError::Validation(format!(
            "at most {} Authors and {MAX_SERIES} Series",
            crate::limits::EDITION_AUTHORS
        )));
    }
    let authors = input
        .authors
        .iter()
        .map(|a| Name::typed(a, "an Author name").map(AuthorIdentity::named))
        .collect::<Result<Vec<_>, _>>()?;
    let series = input
        .series
        .iter()
        .map(|s| {
            Name::typed(&s.name, "a Series name")
                .map(|name| SeriesSeed::named(name, s.position.as_deref()))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    // Also makes two requests for one ASIN take turns.
    links::lock(&mut tx).await?;
    let known = sqlx::query_scalar!("SELECT id FROM editions WHERE asin = $1", asin.0)
        .fetch_optional(&mut *tx)
        .await?;
    let (status, id) = if let Some(id) = known.or(input.edition_id) {
        let taken = sqlx::query_scalar!(
            "UPDATE editions SET
                 asin = COALESCE(asin, $2),
                 duration_minutes = COALESCE(duration_minutes, $3),
                 updated_at = $4
             WHERE id = $1 AND format = 'audio'
             RETURNING id",
            id,
            asin.0,
            minutes,
            now,
        )
        .fetch_optional(&mut *tx)
        .await?;
        // One whose Format was corrected since is still the Edition of its ASIN.
        if taken.is_none() && known.is_none() {
            return Err(if by_id(&mut tx, id).await?.is_some() {
                ApiError::Validation("edition_id is not an audio Edition".into())
            } else {
                ApiError::NotFound
            });
        }
        (StatusCode::OK, EditionId::from(id))
    } else {
        let id = EditionId::new();
        sqlx::query!(
            "INSERT INTO editions
                 (id, title, language, format, source, created_at, duration_minutes, asin)
             VALUES ($1, $2, $3, 'audio', 'audible', $4, $5, $6)",
            id.get(),
            title as Title,
            language as Option<Language>,
            now,
            minutes,
            asin.0,
        )
        .execute(&mut *tx)
        .await?;
        links::set_by_identity(&mut tx, id, &authors, false, now).await?;
        seed::apply(&mut tx, id, &series, user.id, now).await?;
        (StatusCode::CREATED, id)
    };
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok((status, Json(edition)))
}
