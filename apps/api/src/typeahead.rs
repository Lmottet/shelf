//! The one rule by which a typed name suggests Authors, Series and members: the
//! database's `match_key` of the query is found anywhere in the name's, names
//! starting with it come first, then alphabetically, up to 20 (25 among names
//! already at hand).

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::ApiError;

/// An Author or a Series as a search for one answers it: the count tells apart
/// two names that read alike.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub(crate) struct Counted {
    pub(crate) id: uuid::Uuid,
    pub(crate) name: String,
    /// The Editions under it.
    pub(crate) books: i32,
}

/// The rows of each key, which come in key order, as one group each.
pub(crate) fn grouped(rows: impl IntoIterator<Item = (String, Counted)>) -> Vec<Vec<Counted>> {
    let mut groups: Vec<Vec<Counted>> = Vec::new();
    let mut last = None;
    for (key, one) in rows {
        match groups.last_mut() {
            Some(group) if last.as_deref() == Some(key.as_str()) => group.push(one),
            _ => groups.push(vec![one]),
        }
        last = Some(key);
    }
    groups
}

/// `?q=`, what the User has typed so far.
#[derive(Deserialize)]
pub(crate) struct Typed {
    q: String,
}

/// What to search for: the match key of the query. 422 when there is nothing
/// left to match, which would otherwise suggest everyone.
pub(crate) async fn key(db: &PgPool, typed: &Typed) -> Result<String, ApiError> {
    let key = sqlx::query_scalar!(r#"SELECT match_key($1) AS "key!""#, typed.q)
        .fetch_one(db)
        .await?;
    if key.is_empty() {
        return Err(ApiError::Validation("q must not be blank".into()));
    }
    Ok(key)
}

/// The match keys of names already at hand, in their order.
pub(crate) async fn keys(db: &PgPool, names: &[String]) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT match_key(n.name) AS "key!"
           FROM unnest($1::text[]) WITH ORDINALITY AS n(name, position)
           ORDER BY n.position"#,
        names,
    )
    .fetch_all(db)
    .await
}

/// The positions in `names` of those `typed` suggests, in the order they are
/// suggested. Unlike a search of the catalogue, nothing typed suggests from
/// all of them, and up to 25 are suggested: what a Discord command takes.
pub(crate) async fn among(
    db: &PgPool,
    names: &[String],
    typed: &str,
) -> Result<Vec<usize>, sqlx::Error> {
    let found = sqlx::query_scalar!(
        r#"SELECT n.position AS "position!"
           FROM unnest($1::text[]) WITH ORDINALITY AS n(name, position),
                LATERAL (SELECT match_key(n.name) AS key) AS held,
                (SELECT match_key($2) AS key) AS asked
           WHERE $2 = '' OR (asked.key <> '' AND strpos(held.key, asked.key) > 0)
           ORDER BY starts_with(held.key, asked.key) DESC, held.key, n.name, n.position
           LIMIT 25"#,
        names,
        typed,
    )
    .fetch_all(db)
    .await?;
    // Positions count from 1.
    Ok(found
        .into_iter()
        .filter_map(|at| usize::try_from(at - 1).ok())
        .collect())
}

/// `query_as!($out, ..)` of the `id` and `name` that `$key` suggests from
/// `$table`, which has a `match_key` column. `strpos`, so `%` and `_` are only
/// themselves.
macro_rules! suggestions {
    ($out:ident, $table:tt, $links:tt, $column:tt, $key:expr) => {
        sqlx::query_as!(
            $out,
            r#"SELECT id, name, (SELECT count(*) FROM "#
                + $links
                + " l WHERE l."
                + $column
                + r#" = t.id)::int AS "books!" FROM "#
                + $table
                + " t WHERE strpos(match_key, $1) > 0
                    ORDER BY starts_with(match_key, $1) DESC, match_key, name, id
                    LIMIT 20",
            $key
        )
    };
}
pub(crate) use suggestions;
