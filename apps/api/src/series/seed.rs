//! The memberships a provider suggests for an Edition a scan creates. Open
//! Library's are matched to Series by `ol_series_key`, or by one a merge
//! dropped; the BnF's, which have no key, by name. Like
//! [`super::memberships`], it knows nothing of [`crate::editions`], which
//! builds on it.

use std::collections::{HashMap, HashSet};

use sqlx::{Connection, PgConnection, PgPool};
use time::OffsetDateTime;

use super::memberships::{self, Label, Place, Position};
use crate::{
    error::ApiError,
    ids::{EditionId, SeriesId, UserId},
    text::{self, Name},
};

/// Where a provider says a book sits in one of its series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeriesSeed {
    /// Open Library's id of the series, `OL…L`; `None` for a series only its
    /// name identifies.
    pub(crate) ol_key: Option<String>,
    /// The name to create the Series with, if Shelf has none for it. With a
    /// key, `None` when it did not need asking for, or could not be had.
    pub(crate) name: Option<Name>,
    /// The name was needed and could not be had.
    pub(crate) name_unread: bool,
    place: Place,
}

impl SeriesSeed {
    /// A series Open Library has under `ol_key`, its name not yet read.
    pub(crate) fn keyed(ol_key: &str, printed: Option<&str>) -> Self {
        Self {
            ol_key: Some(ol_key.to_string()),
            name: None,
            name_unread: false,
            place: place(printed),
        }
    }

    /// A series known by its name alone.
    pub(crate) fn named(name: Name, printed: Option<&str>) -> Self {
        Self {
            ol_key: None,
            name: Some(name),
            name_unread: false,
            place: place(printed),
        }
    }
}

/// A plain number with at most two decimals is the Series position, and
/// nothing is kept as printed: providers count in publication order. Anything
/// else is the label only, cut to what a label holds.
fn place(printed: Option<&str>) -> Place {
    let printed = printed.map(text::without_nuls);
    let printed = printed.as_deref().map(str::trim);
    let position = printed.and_then(plain_number);
    let label = match printed {
        Some(printed) if position.is_none() => Label::truncated(printed),
        _ => None,
    };
    Place { position, label }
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

/// Those of these Open Library series ids that lead to no Series.
pub(crate) async fn unknown_keys(db: &PgPool, keys: &[String]) -> Result<Vec<String>, ApiError> {
    let unknown = sqlx::query_scalar!(
        r#"SELECT key AS "key!" FROM unnest($1::text[]) AS asked (key)
         WHERE NOT EXISTS (SELECT 1 FROM series WHERE ol_series_key = key)
           AND NOT EXISTS (SELECT 1 FROM series_former_keys WHERE ol_series_key = key)"#,
        keys,
    )
    .fetch_all(db)
    .await?;
    Ok(unknown)
}

/// Put a new Edition where the seeds say, creating the Series that are missing.
/// A seed with no Series and no name to create one is skipped. Call it in the
/// transaction that creates the Edition, after
/// [`links::lock`](crate::authors::links::lock), so no other seed adds a key
/// meanwhile: an existing Edition is the Users' to curate.
pub(crate) async fn apply(
    tx: &mut PgConnection,
    edition: EditionId,
    seeds: &[SeriesSeed],
    added_by: UserId,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    if seeds.is_empty() {
        return Ok(());
    }
    let keys: Vec<String> = seeds.iter().filter_map(|s| s.ol_key.clone()).collect();
    let known = lock_by_key(tx, &keys).await?;
    // Two keys lead to one Series after a merge: as in the merge, the place
    // under the key it has wins.
    let mut seeds: Vec<&SeriesSeed> = seeds.iter().collect();
    let found = |s: &SeriesSeed| s.ol_key.as_ref().and_then(|key| known.get(key));
    seeds.sort_by_key(|s| found(s).is_some_and(|k| k.by_former_key));
    let mut placed = HashSet::new();
    for seed in seeds {
        let series = if let Some(found) = found(seed) {
            found.id
        } else if let Some(name) = &seed.name {
            // Only a series with no key is known by its name.
            let namesake = match seed.ol_key {
                Some(_) => None,
                None => lock_by_name(tx, name).await?,
            };
            if let Some(namesake) = namesake {
                namesake
            } else {
                let id = SeriesId::new();
                sqlx::query!(
                    "INSERT INTO series (id, name, ol_series_key, created_at, updated_at)
                     VALUES ($1, $2, $3, $4, $4)",
                    id.get(),
                    name.as_str(),
                    seed.ol_key,
                    now,
                )
                .execute(&mut *tx)
                .await?;
                id
            }
        } else {
            continue;
        };
        if placed.insert(series) {
            memberships::set(tx, edition, series, &seed.place, added_by, now).await?;
        }
    }
    Ok(())
}

/// Keep the key that `into` will not have once `from` is merged into it, and
/// those `from` was itself still found by. Call it with both Series locked,
/// before `from` is deleted, which would forget the latter.
pub(super) async fn remember_keys(
    tx: &mut PgConnection,
    from: SeriesId,
    into: SeriesId,
) -> Result<(), ApiError> {
    let (from, into) = (from.get(), into.get());
    sqlx::query!(
        "UPDATE series_former_keys SET series_id = $2 WHERE series_id = $1",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    // Already kept for some Series, if the previous release gave it to `from`
    // during a deploy: it goes where `from` goes.
    sqlx::query!(
        "INSERT INTO series_former_keys (ol_series_key, series_id)
         SELECT merged.ol_series_key, survivor.id
         FROM series merged CROSS JOIN series survivor
         WHERE merged.id = $1 AND survivor.id = $2
           AND merged.ol_series_key IS NOT NULL AND survivor.ol_series_key IS NOT NULL
         ON CONFLICT (ol_series_key) DO UPDATE SET series_id = EXCLUDED.series_id",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    // A key the survivor has, or is about to get, is no former one.
    sqlx::query!(
        "DELETE FROM series_former_keys f
         USING series merged, series survivor
         WHERE merged.id = $1 AND survivor.id = $2
           AND f.ol_series_key = COALESCE(survivor.ol_series_key, merged.ol_series_key)",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The Series an Open Library key leads to.
struct Found {
    id: SeriesId,
    /// The key was another Series', merged into this one.
    by_former_key: bool,
}

/// The Series these keys lead to (the one that has the key, else the one a
/// merge dropped it for), locked until commit so none can be merged or deleted
/// before its membership is in. All at once, in id order as [`super::merge`]
/// does: the two cannot deadlock.
async fn lock_by_key(
    tx: &mut PgConnection,
    keys: &[String],
) -> Result<HashMap<String, Found>, ApiError> {
    loop {
        // A savepoint, so that trying again first lets go of these locks:
        // taking one more while holding them would break the id order.
        let mut attempt = tx.begin().await?;
        let held = sqlx::query!(
            r#"SELECT s.id, asked.key AS "key!",
                    s.ol_series_key IS DISTINCT FROM asked.key AS "by_former_key!"
             FROM unnest($1::text[]) AS asked (key)
             JOIN series s ON s.id = COALESCE(
                 (SELECT id FROM series WHERE ol_series_key = asked.key),
                 (SELECT series_id FROM series_former_keys WHERE ol_series_key = asked.key))
             ORDER BY s.id FOR KEY SHARE OF s"#,
            keys,
        )
        .fetch_all(&mut *attempt)
        .await?;
        // A new statement sees a merge the lock waited for, which drops the
        // merged Series above and made its key lead to the survivor.
        let there = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM unnest($1::text[]) AS asked (key)
             WHERE EXISTS (SELECT 1 FROM series WHERE ol_series_key = asked.key)
                OR EXISTS (SELECT 1 FROM series_former_keys WHERE ol_series_key = asked.key)"#,
            keys,
        )
        .fetch_one(&mut *attempt)
        .await?;
        if usize::try_from(there).is_ok_and(|there| there == held.len()) {
            attempt.commit().await?;
            let by_key = held.into_iter().map(|s| {
                let found = Found {
                    id: s.id.into(),
                    by_former_key: s.by_former_key,
                };
                (s.key, found)
            });
            return Ok(by_key.collect());
        }
        attempt.rollback().await?;
    }
}

/// The oldest Series bearing this name (the database's `match_key`). All that
/// bear it are locked, in id order, and waited for as in [`lock_by_key`].
pub(super) async fn lock_by_name(
    tx: &mut PgConnection,
    name: &Name,
) -> Result<Option<SeriesId>, ApiError> {
    loop {
        let mut attempt = tx.begin().await?;
        let held = sqlx::query!(
            "SELECT id, created_at FROM series
             WHERE match_key = match_key($1) ORDER BY id FOR KEY SHARE",
            name.as_str(),
        )
        .fetch_all(&mut *attempt)
        .await?;
        let there = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!" FROM series WHERE match_key = match_key($1)"#,
            name.as_str(),
        )
        .fetch_one(&mut *attempt)
        .await?;
        if usize::try_from(there).is_ok_and(|there| there == held.len()) {
            attempt.commit().await?;
            let oldest = held.into_iter().min_by_key(|s| (s.created_at, s.id));
            return Ok(oldest.map(|s| SeriesId::from(s.id)));
        }
        attempt.rollback().await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The position and label a printed position is kept as.
    fn kept(printed: Option<&str>) -> (Option<Position>, Option<String>) {
        let seed = SeriesSeed::keyed("OL1L", printed);
        let label = seed.place.label.map(|l| format!("{l:?}"));
        (seed.place.position, label)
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
            assert_eq!(kept(Some(printed)), number(position), "{printed}");
        }
    }

    #[test]
    fn anything_else_is_the_label_only() {
        for printed in [
            "1-4", "1.5, 3.5", "1-3.5", "1-13", "1-7", "T4", "1e2", "+1", "-1", "NaN", "1.", ".5",
            "1.000", "10000",
        ] {
            assert_eq!(kept(Some(printed)), label(printed), "{printed}");
        }
    }

    #[test]
    fn no_position_is_a_membership_with_neither() {
        for printed in [None, Some(""), Some("  ")] {
            assert_eq!(kept(printed), (None, None), "{printed:?}");
        }
    }

    #[test]
    fn a_long_position_is_cut_to_a_label() {
        let cut = label(&"é".repeat(50));
        assert_eq!(kept(Some(&"é".repeat(51))), cut);
        assert_eq!(kept(Some(&"é".repeat(50))), cut);
    }
}
