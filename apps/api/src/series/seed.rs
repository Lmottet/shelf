//! The memberships Open Library suggests for an Edition a scan creates, matched
//! to Series by `ol_series_key`. Like [`super::memberships`], it knows nothing
//! of [`crate::editions`], which builds on it.

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use super::memberships::{self, Label, Position};
use crate::{
    error::ApiError,
    ids::{EditionId, SeriesId, UserId},
};

/// Where Open Library says a book sits in one of its series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeriesSeed {
    /// Open Library's id of the series, `OL…L`.
    pub(crate) ol_key: String,
    /// The name to create the Series with, if Shelf has none under this key.
    /// `None` when it did not need asking for, or could not be had.
    pub(crate) name: Option<String>,
    position: Option<Position>,
    label: Option<Label>,
}

impl SeriesSeed {
    /// A plain number with at most two decimals is the Series position, and
    /// nothing is kept as printed: Open Library counts in publication order.
    /// Anything else is the label only. `None` if it is too long for a label,
    /// since a membership without it would say less than Open Library did.
    pub(crate) fn new(ol_key: &str, printed: Option<&str>) -> Option<Self> {
        let printed = printed.map(str::trim).filter(|p| !p.is_empty());
        let position = printed.and_then(plain_number);
        let label = match printed {
            Some(printed) if position.is_none() => Some(Label::parse(printed)?),
            _ => None,
        };
        Some(Self {
            ol_key: ol_key.to_string(),
            name: None,
            position,
            label,
        })
    }
}

/// Digits, with at most two more after a point.
fn plain_number(text: &str) -> Option<Position> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (whole, decimals) = text.split_once('.').unwrap_or((text, "0"));
    if !(digits(whole) && digits(decimals) && decimals.len() <= 2) {
        return None;
    }
    Position::new(text.parse().ok()?)
}

/// Those of these Open Library series ids that no Series has.
pub(crate) async fn unknown_keys(db: &PgPool, keys: &[String]) -> Result<Vec<String>, ApiError> {
    let unknown = sqlx::query_scalar!(
        r#"SELECT key AS "key!" FROM unnest($1::text[]) AS asked (key)
         WHERE NOT EXISTS (SELECT 1 FROM series WHERE ol_series_key = key)"#,
        keys,
    )
    .fetch_all(db)
    .await?;
    Ok(unknown)
}

/// Put a new Edition where the seeds say, creating the Series that are missing.
/// A seed with no Series and no name to create one is skipped. Call it in the
/// transaction that creates the Edition: an existing one is the Users' to
/// curate.
pub(crate) async fn apply(
    tx: &mut PgConnection,
    edition: EditionId,
    seeds: &[SeriesSeed],
    added_by: UserId,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    for seed in seeds {
        if let Some(name) = &seed.name {
            sqlx::query!(
                "INSERT INTO series (id, name, ol_series_key, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $4)
                 ON CONFLICT (ol_series_key) DO NOTHING",
                SeriesId::new().get(),
                name,
                seed.ol_key,
                now,
            )
            .execute(&mut *tx)
            .await?;
        }
        // Locked, so an Admin cannot delete it before the membership is in.
        let series = sqlx::query_scalar!(
            "SELECT id FROM series WHERE ol_series_key = $1 FOR KEY SHARE",
            seed.ol_key,
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(series) = series {
            let label = seed.label.as_ref();
            memberships::set(
                tx,
                edition,
                SeriesId::from(series),
                seed.position,
                label,
                added_by,
                now,
            )
            .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The position and label a printed position is kept as.
    fn kept(printed: Option<&str>) -> Option<(Option<Position>, Option<String>)> {
        let seed = SeriesSeed::new("OL1L", printed)?;
        let label = seed.label.map(|l| format!("{l:?}"));
        Some((seed.position, label))
    }

    fn number(n: f64) -> (Option<Position>, Option<String>) {
        (Position::new(n), None)
    }

    fn label(text: &str) -> (Option<Position>, Option<String>) {
        (None, Label::parse(text).map(|l| format!("{l:?}")))
    }

    #[test]
    fn a_plain_number_is_the_position_and_has_no_label() {
        for (printed, position) in [
            ("5", 5.0),
            ("1", 1.0),
            ("3.5", 3.5),
            ("0.5", 0.5),
            ("8", 8.0),
            (" 4.10 ", 4.1),
            ("9999.99", 9999.99),
        ] {
            assert_eq!(kept(Some(printed)), Some(number(position)), "{printed}");
        }
    }

    #[test]
    fn anything_else_is_the_label_only() {
        for printed in [
            "1-4", "1.5, 3.5", "1-3.5", "1-13", "1-7", "T4", "1e2", "+1", "-1", "NaN", "1.", ".5",
            "1.000", "10000",
        ] {
            assert_eq!(kept(Some(printed)), Some(label(printed)), "{printed}");
        }
    }

    #[test]
    fn no_position_is_a_membership_with_neither() {
        for printed in [None, Some(""), Some("  ")] {
            assert_eq!(kept(printed), Some((None, None)), "{printed:?}");
        }
    }

    #[test]
    fn a_position_too_long_for_a_label_drops_the_seed() {
        assert_eq!(kept(Some(&"é".repeat(51))), None);
        assert_eq!(kept(Some(&"é".repeat(50))), Some(label(&"é".repeat(50))));
    }
}
