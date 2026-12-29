//! What the References of a Blog Post and of a Meeting share: holding the
//! catalogue rows they point at. Each keeps its own table and the rest of its
//! rules, in [`crate::blog::references`] and [`crate::meetings::references`].

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{ApiError, ProblemCode};

/// Refuse a target that does not exist, and hold the others until commit, so
/// that none is deleted or merged away under the write. Each list names a
/// target once.
///
/// Ask before locking the Post or the Meeting. Targets are locked first,
/// Editions, then Series, then Authors, each in id order as a merge locks its
/// pair: a save, a merge and a deletion cannot deadlock.
pub(crate) async fn hold_targets(
    tx: &mut PgConnection,
    editions: &[Uuid],
    series: &[Uuid],
    authors: &[Uuid],
) -> Result<(), ApiError> {
    let found_editions = sqlx::query_scalar!(
        "SELECT id FROM editions WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
        editions,
    )
    .fetch_all(&mut *tx)
    .await?;
    let found_series = sqlx::query_scalar!(
        "SELECT id FROM series WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
        series,
    )
    .fetch_all(&mut *tx)
    .await?;
    let found_authors = sqlx::query_scalar!(
        "SELECT id FROM authors WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
        authors,
    )
    .fetch_all(&mut *tx)
    .await?;
    if found_editions.len() + found_series.len() + found_authors.len()
        < editions.len() + series.len() + authors.len()
    {
        return Err(ApiError::Refused {
            code: ProblemCode::ReferenceNotFound,
            detail: "a Reference names nothing in the shared catalogue".into(),
        });
    }
    Ok(())
}
