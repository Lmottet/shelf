//! Which Series an Edition is in, and where. The only writer of
//! `edition_series`. It knows nothing of [`crate::editions`], which builds on
//! it, so an Edition write can add memberships in its own transaction.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::{ApiError, on_constraint},
    ids::{EditionId, SeriesId, UserId},
    text,
};

/// A Series an Edition is in, as the Edition lists it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct SeriesMembership {
    series_id: Uuid,
    /// The Series' name.
    name: String,
    /// The Series position, with at most two decimals.
    position: Option<f64>,
    /// The position as printed.
    label: Option<String>,
}

/// A Series position: 0 to 9999.99, held exactly as hundredths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Position(i32);

impl Position {
    /// Only a number that two decimals write in full.
    pub(crate) fn new(number: f64) -> Option<Self> {
        if !(0.0..=9999.99).contains(&number) {
            return None;
        }
        // The shortest text that reads back as this number: what was sent.
        let text = number.to_string();
        let (whole, decimals) = text.split_once('.').unwrap_or((&text, ""));
        if decimals.len() > 2 {
            return None;
        }
        format!("{whole}{decimals:0<2}").parse().ok().map(Self)
    }

    /// The position as the wire writes it.
    pub(super) fn number(self) -> f64 {
        Self::from_hundredths(self.0)
    }

    fn from_hundredths(hundredths: i32) -> f64 {
        f64::from(hundredths) / 100.0
    }
}

/// A position as printed ("T4 – partie 1"): trimmed, not blank, at most 50
/// characters.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Label(String);

impl Label {
    pub(crate) const MAX_CHARS: usize = 50;

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        text::typed(raw, Self::MAX_CHARS).map(Self)
    }

    /// What a provider printed: too long is cut short.
    pub(super) fn truncated(raw: &str) -> Option<Self> {
        text::provided(raw, Self::MAX_CHARS).map(Self)
    }
}

/// Where an Edition sits in a Series; either part may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) position: Option<Position>,
    pub(crate) label: Option<Label>,
}

/// Add the Edition to the Series, or replace where it sits there. `added_by`
/// stays whoever added it first. `false` if there is no such Series.
pub(crate) async fn set(
    tx: &mut PgConnection,
    edition: EditionId,
    series: SeriesId,
    place: &Place,
    added_by: UserId,
    now: OffsetDateTime,
) -> Result<bool, ApiError> {
    let done = sqlx::query!(
        "INSERT INTO edition_series
             (edition_id, series_id, position_hundredths, label, added_by, created_at, updated_at)
         SELECT $1, id, $3, $4, $5, $6, $6 FROM series WHERE id = $2 FOR KEY SHARE
         ON CONFLICT (edition_id, series_id) DO UPDATE SET
             position_hundredths = EXCLUDED.position_hundredths,
             label = EXCLUDED.label,
             updated_at = EXCLUDED.updated_at",
        edition.get(),
        series.get(),
        place.position as Option<Position>,
        place.label.as_ref() as Option<&Label>,
        added_by.get(),
        now,
    )
    .execute(tx)
    .await
    // A manual Edition deleted since it was checked.
    .map_err(on_constraint(
        "edition_series_edition_id_fkey",
        ApiError::NotFound,
    ))?;
    Ok(done.rows_affected() == 1)
}

/// Take the Edition out of the Series. `false` if it was not in it.
pub(crate) async fn remove(
    tx: &mut PgConnection,
    edition: EditionId,
    series: SeriesId,
) -> Result<bool, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM edition_series WHERE edition_id = $1 AND series_id = $2",
        edition.get(),
        series.get(),
    )
    .execute(tx)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Move every membership of `from` to `into`, as it is. An Edition already in
/// `into` keeps that one, and its membership of `from` stays behind, to go with
/// the Series.
pub(super) async fn move_all(
    tx: &mut PgConnection,
    from: SeriesId,
    into: SeriesId,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query!(
        "UPDATE edition_series m SET series_id = $2, updated_at = $3
         WHERE m.series_id = $1
           AND NOT EXISTS (SELECT 1 FROM edition_series kept
                           WHERE kept.edition_id = m.edition_id AND kept.series_id = $2)",
        from.get(),
        into.get(),
        now,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// The memberships of each of these Editions, by Series name; an Edition in no
/// Series has no entry.
pub(crate) async fn of_editions(
    db: &mut sqlx::PgConnection,
    editions: &[Uuid],
) -> Result<HashMap<Uuid, Vec<SeriesMembership>>, ApiError> {
    let rows = sqlx::query!(
        "SELECT m.edition_id, s.id, s.name, m.position_hundredths, m.label
         FROM edition_series m JOIN series s ON s.id = m.series_id
         WHERE m.edition_id = ANY($1)
         ORDER BY s.match_key, s.id",
        editions,
    )
    .fetch_all(&mut *db)
    .await?;
    let mut by_edition: HashMap<Uuid, Vec<SeriesMembership>> = HashMap::new();
    for row in rows {
        by_edition
            .entry(row.edition_id)
            .or_default()
            .push(SeriesMembership {
                series_id: row.id,
                name: row.name,
                position: row.position_hundredths.map(Position::from_hundredths),
                label: row.label,
            });
    }
    Ok(by_edition)
}

/// The other Editions at the same position as this one in a Series both are in,
/// each once and in no order; whether a viewer may see them is not asked here.
/// A membership without a position matches nothing.
pub(crate) async fn sharing_a_place(
    db: &PgPool,
    edition: EditionId,
) -> Result<Vec<Uuid>, ApiError> {
    let others = sqlx::query_scalar!(
        "SELECT DISTINCT other.edition_id
         FROM edition_series own
         JOIN edition_series other
           ON other.series_id = own.series_id
          AND other.position_hundredths = own.position_hundredths
         WHERE own.edition_id = $1 AND other.edition_id <> $1
           AND other.position_hundredths IS NOT NULL",
        edition.get(),
    )
    .fetch_all(db)
    .await?;
    Ok(others)
}

/// An Edition in a Series, as one viewer of the Series sees it.
pub(super) struct PlacedEdition {
    pub(super) edition: Uuid,
    pub(super) position: Option<Position>,
    pub(super) label: Option<String>,
    pub(super) in_my_library: bool,
}

/// Every Edition in the Series, whether or not the viewer may see it, in
/// reading order: by position (none last), publication year (unknown last), then title.
pub(super) async fn of_series(
    db: &PgPool,
    series: SeriesId,
    viewer: UserId,
    language: Option<&str>,
) -> Result<Vec<PlacedEdition>, ApiError> {
    let placed = sqlx::query_as!(
        PlacedEdition,
        r#"SELECT e.id AS edition,
                  m.position_hundredths AS "position: Position",
                  m.label,
                  EXISTS (SELECT 1 FROM library_items i
                          WHERE i.edition_id = e.id AND i.user_id = $2) AS "in_my_library!"
           FROM edition_series m JOIN editions e ON e.id = m.edition_id
           WHERE m.series_id = $1
             AND ($3::text IS NULL OR e.language = $3)
           ORDER BY m.position_hundredths NULLS LAST, e.publication_year NULLS LAST,
                    match_key(e.title), e.title, e.id"#,
        series.get(),
        viewer.get(),
        language,
    )
    .fetch_all(db)
    .await?;
    Ok(placed)
}
