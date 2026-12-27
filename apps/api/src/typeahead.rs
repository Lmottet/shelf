//! The one rule by which a typed name suggests Authors and Series: the
//! database's `match_key` of the query is found anywhere in the name's, names
//! starting with it come first, then alphabetically, up to 20.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::ApiError;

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

/// The match keys of names already at hand, in their order, for suggesting
/// among them.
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

/// `query_as!($out, ..)` of the `id` and `name` that `$key` suggests from
/// `$table`, which has a `match_key` column. `strpos`, so `%` and `_` are only
/// themselves.
macro_rules! suggestions {
    ($out:ident, $table:tt, $key:expr) => {
        sqlx::query_as!(
            $out,
            "SELECT id, name FROM "
                + $table
                + " WHERE strpos(match_key, $1) > 0
                    ORDER BY starts_with(match_key, $1) DESC, match_key, name, id
                    LIMIT 20",
            $key
        )
    };
}
pub(crate) use suggestions;
