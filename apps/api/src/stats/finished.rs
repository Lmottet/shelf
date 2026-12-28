//! The finished Readings of one Library, listed: exactly the ones
//! `books_finished` counts for the same period.

use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{Period, StatsQuery, Subject};
use crate::{
    auth::AuthUser,
    day::Day,
    editions::{self, Edition},
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
    ids::LibraryId,
    items::Outcome,
    readings::history,
    state::AppState,
};

/// One finished Reading, with the book it was of.
#[derive(Serialize, ToSchema)]
pub(crate) struct FinishedReading {
    reading_id: Uuid,
    library_item_id: Uuid,
    /// The Edition of the Reading's Library Item.
    edition: Edition,
    /// Null when the date is unknown.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// The Library Item's rating, 1 to 5, or null when unrated.
    rating: Option<i16>,
}

async fn finished(
    db: &PgPool,
    subject: Subject,
    period: Period,
) -> Result<Json<Vec<FinishedReading>>, ApiError> {
    let history = history::of(db, subject.owner).await?;
    let mut ended: Vec<_> = history.ended().collect();
    ended.retain(|r| r.outcome == Outcome::Finished && period.holds_ended(r.on));
    let edition_ids: Vec<Uuid> = ended.iter().map(|r| r.edition).collect();
    let editions = editions::by_ids(&mut *db.acquire().await?, &edition_ids).await?;
    // Newest first: `ended` is oldest first. A re-read repeats its Edition.
    Ok(Json(
        ended
            .into_iter()
            .rev()
            .filter_map(|r| {
                Some(FinishedReading {
                    reading_id: r.reading,
                    library_item_id: r.item,
                    edition: editions.get(&r.edition)?.clone(),
                    finished_on: r.on.map(Day),
                    rating: r.rating,
                })
            })
            .collect(),
    ))
}

/// List the books you finished.
///
/// One entry per finished Reading, so a re-read appears again, in a year or
/// over all time when none is asked for. Newest finish date first; on one day,
/// the last recorded first. Those finished on an unknown date are listed over
/// all time only, after the others.
#[utoipa::path(
    get,
    operation_id = "list_own_finished_readings",
    path = "/me/library/finished-readings",
    tag = "stats",
    params(("year" = Option<i32>, Query, description = "A year, 1 to 9999; all time when left out")),
    responses(
        (status = 200, description = "Your finished Readings, newest first", body = Vec<FinishedReading>),
        (status = 422, description = "The year is not 1 to 9999", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_own(
    user: AuthUser,
    State(state): State<AppState>,
    Query(query): Query<StatsQuery>,
) -> Result<Json<Vec<FinishedReading>>, ApiError> {
    let period = Period::of(query.year)?;
    finished(&state.db, Subject::own(user.id), period).await
}

/// List the books a Library's owner finished.
///
/// One entry per finished Reading, so a re-read appears again, in a year or
/// over all time when none is asked for. Newest finish date first; on one day,
/// the last recorded first. Those finished on an unknown date are listed over
/// all time only, after the others.
#[utoipa::path(
    get,
    operation_id = "list_library_finished_readings",
    path = "/libraries/{id}/finished-readings",
    tag = "stats",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("year" = Option<i32>, Query, description = "A year, 1 to 9999; all time when left out"),
    ),
    responses(
        (status = 200, description = "The Library's finished Readings, newest first", body = Vec<FinishedReading>),
        (status = 404, description = "No such Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The year is not 1 to 9999", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_of_library(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
    Query(query): Query<StatsQuery>,
) -> Result<Json<Vec<FinishedReading>>, ApiError> {
    let period = Period::of(query.year)?;
    let subject = Subject::of_library(&state.db, user.id, id).await?;
    finished(&state.db, subject, period).await
}
