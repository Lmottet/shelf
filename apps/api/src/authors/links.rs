//! Which Authors an Edition lists, and how a name finds its Author. The only
//! writer of `edition_authors` and of the `editions.authors` mirror. It knows
//! nothing of [`crate::editions`], which builds on it.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    ids::{AuthorId, EditionId},
    text::Name,
};

/// An Author as an Edition lists them.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AuthorRef {
    pub(super) id: Uuid,
    pub(super) name: String,
}

/// An Author as a User or an Admin gives them: one picked, or a new one typed.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AuthorInput {
    /// An existing Author.
    Id(Uuid),
    /// A new Author by this name, at most 500 characters, even if another
    /// Author has it.
    Name(String),
}

/// What a source knows about a person who wrote something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthorIdentity {
    name: Name,
    ol_author_id: Option<String>,
    wikidata_id: Option<String>,
}

impl AuthorIdentity {
    /// Someone known by name only.
    pub(crate) fn named(name: Name) -> Self {
        Self {
            name,
            ol_author_id: None,
            wikidata_id: None,
        }
    }

    /// Someone Open Library has a record of.
    pub(crate) fn from_open_library(
        name: Name,
        ol_author_id: &str,
        wikidata_id: Option<&str>,
    ) -> Self {
        Self {
            ol_author_id: Some(ol_author_id.to_string()),
            wikidata_id: wikidata_id.map(str::to_string),
            ..Self::named(name)
        }
    }

    pub(crate) fn into_name(self) -> String {
        self.name.into_inner()
    }
}

/// One writer of Authors at a time, until commit, so two first books of a new
/// Author cannot each create them. Call it first in any transaction that
/// changes an Edition's Authors or an Author's name, before touching
/// `editions` or `authors`: that one order cannot deadlock. Its own statement,
/// so the queries that follow see what the previous holder committed.
pub(crate) async fn lock(tx: &mut PgConnection) -> Result<(), ApiError> {
    sqlx::query!(
        r#"SELECT pg_advisory_xact_lock(hashtextextended('shelf.authors', 0))::text AS "lock""#
    )
    .fetch_one(&mut *tx)
    .await?;
    Ok(())
}

/// The Author this identity names: by Open Library id, then Wikidata id, then
/// name (the database's `match_key`), else a new one. A match by Wikidata id or
/// name learns the ids the Author lacks. Nobody else can hold one of those,
/// since its holder would have matched first. An Open Library match is left as
/// it is: the Wikidata id it might lack can already be another Author's.
async fn match_or_create(
    tx: &mut PgConnection,
    who: &AuthorIdentity,
    now: OffsetDateTime,
) -> Result<Uuid, ApiError> {
    let found = sqlx::query!(
        r#"SELECT id, (ol_author_id = $1) IS TRUE AS "by_ol_id!" FROM authors
         WHERE ol_author_id = $1 OR wikidata_id = $2 OR match_key = match_key($3)
         ORDER BY (ol_author_id = $1) IS TRUE DESC, (wikidata_id = $2) IS TRUE DESC,
                  created_at, id
         LIMIT 1"#,
        who.ol_author_id,
        who.wikidata_id,
        who.name.as_str(),
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(found) = found else {
        return create(tx, who, now).await;
    };
    if !found.by_ol_id {
        let (ol, wikidata) = (who.ol_author_id.as_deref(), who.wikidata_id.as_deref());
        fill_ids(tx, found.id, ol, wikidata, now).await?;
    }
    Ok(found.id)
}

/// Give the Author the ids they lack; one already set stays.
async fn fill_ids(
    tx: &mut PgConnection,
    author: Uuid,
    ol_author_id: Option<&str>,
    wikidata_id: Option<&str>,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    sqlx::query!(
        "UPDATE authors
         SET ol_author_id = COALESCE(ol_author_id, $2),
             wikidata_id = COALESCE(wikidata_id, $3),
             updated_at = $4
         WHERE id = $1
           AND (ol_author_id IS NULL AND $2::text IS NOT NULL
                OR wikidata_id IS NULL AND $3::text IS NOT NULL)",
        author,
        ol_author_id,
        wikidata_id,
        now,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// A new Author, whoever else has the same name.
async fn create(
    tx: &mut PgConnection,
    who: &AuthorIdentity,
    now: OffsetDateTime,
) -> Result<Uuid, ApiError> {
    let id = AuthorId::new().get();
    sqlx::query!(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        id,
        who.name.as_str(),
        who.ol_author_id,
        who.wikidata_id,
        now,
    )
    .execute(tx)
    .await?;
    Ok(id)
}

/// Make these people, matched or created, the Edition's Authors, in order.
/// Call it in the transaction that writes the Edition, after [`lock`].
pub(crate) async fn set_by_identity(
    tx: &mut PgConnection,
    edition: EditionId,
    people: &[AuthorIdentity],
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let mut ids = Vec::with_capacity(people.len());
    for who in people {
        ids.push(match_or_create(tx, who, now).await?);
    }
    set(tx, edition, &ids).await
}

/// Make these, picked or typed, the Edition's Authors, in order. A blank or
/// over-long name or an unknown id is a 422, and the caller's transaction must then be
/// dropped. Call it in the transaction that writes the Edition, after [`lock`].
pub(crate) async fn set_as_given(
    tx: &mut PgConnection,
    edition: EditionId,
    authors: &[AuthorInput],
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let picked: Vec<Uuid> = authors
        .iter()
        .filter_map(|a| match a {
            AuthorInput::Id(id) => Some(*id),
            AuthorInput::Name(_) => None,
        })
        .collect();
    let unknown = sqlx::query_scalar!(
        r#"SELECT p.id AS "id!" FROM unnest($1::uuid[]) AS p (id)
         WHERE NOT EXISTS (SELECT 1 FROM authors a WHERE a.id = p.id)
         LIMIT 1"#,
        &picked
    )
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = unknown {
        return Err(ApiError::Validation(format!("no Author has the id {id}")));
    }
    let mut ids = Vec::with_capacity(authors.len());
    for author in authors {
        ids.push(match author {
            AuthorInput::Id(id) => *id,
            AuthorInput::Name(name) => {
                let name = Name::typed(name, "an Author name")?;
                create(tx, &AuthorIdentity::named(name), now).await?
            }
        });
    }
    set(tx, edition, &ids).await
}

/// Replace the Edition's Authors with these, in order; a repeat keeps its
/// first place. The one write of an Edition's Authors.
async fn set(tx: &mut PgConnection, edition: EditionId, authors: &[Uuid]) -> Result<(), ApiError> {
    let edition = edition.get();
    let mut seen = HashSet::new();
    let authors: Vec<Uuid> = authors
        .iter()
        .copied()
        .filter(|a| seen.insert(*a))
        .collect();
    sqlx::query!("DELETE FROM edition_authors WHERE edition_id = $1", edition)
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "INSERT INTO edition_authors (edition_id, author_id, position)
         SELECT $1, author_id, position::int
         FROM unnest($2::uuid[]) WITH ORDINALITY AS a (author_id, position)",
        edition,
        &authors,
    )
    .execute(&mut *tx)
    .await?;
    mirror(tx, &[edition]).await
}

/// Copy the Authors' names into `editions.authors`, which the previous
/// release still reads. Release B drops this.
async fn mirror(tx: &mut PgConnection, editions: &[Uuid]) -> Result<(), ApiError> {
    sqlx::query!(
        "UPDATE editions e SET authors = ARRAY(
             SELECT a.name FROM edition_authors l JOIN authors a ON a.id = l.author_id
             WHERE l.edition_id = e.id ORDER BY l.position)
         WHERE e.id = ANY($1)",
        editions,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// [`mirror`] every Edition that lists this Author, after their name or links
/// changed.
pub(crate) async fn mirror_author(tx: &mut PgConnection, author: Uuid) -> Result<(), ApiError> {
    let editions = sqlx::query_scalar!(
        "SELECT edition_id FROM edition_authors WHERE author_id = $1",
        author
    )
    .fetch_all(&mut *tx)
    .await?;
    mirror(tx, &editions).await
}

/// Make `into` the Author of everything `from` is, and delete `from`. An
/// Edition listing both keeps one, in the earlier place. `into` gets the ids it
/// lacks. Call it after [`lock`]. 404 unless both exist.
pub(super) async fn merge(
    tx: &mut PgConnection,
    from: AuthorId,
    into: AuthorId,
    now: OffsetDateTime,
) -> Result<AuthorRef, ApiError> {
    let (from, into) = (from.get(), into.get());
    let survivor = sqlx::query_as!(
        AuthorRef,
        "SELECT id, name FROM authors WHERE id = $1",
        into
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    // Where both are listed, the later link goes first, so that the move
    // below never lists `into` twice.
    let listed_both = sqlx::query_scalar!(
        "DELETE FROM edition_authors l USING edition_authors other
         WHERE l.edition_id = other.edition_id
           AND l.author_id IN ($1, $2) AND other.author_id IN ($1, $2)
           AND l.position > other.position
         RETURNING l.edition_id",
        from,
        into,
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE edition_authors SET author_id = $2 WHERE author_id = $1",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE edition_authors l SET position = n.place
         FROM (SELECT edition_id, author_id,
                      row_number() OVER (PARTITION BY edition_id ORDER BY position)::int AS place
               FROM edition_authors WHERE edition_id = ANY($1)) n
         WHERE l.edition_id = n.edition_id AND l.author_id = n.author_id
           AND l.position <> n.place",
        &listed_both,
    )
    .execute(&mut *tx)
    .await?;
    // Deleted before its ids are copied: each belongs to one Author at a time.
    let merged = sqlx::query!(
        "DELETE FROM authors WHERE id = $1 RETURNING ol_author_id, wikidata_id",
        from
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (ol, wikidata) = (merged.ol_author_id, merged.wikidata_id);
    fill_ids(tx, into, ol.as_deref(), wikidata.as_deref(), now).await?;
    mirror_author(tx, into).await?;
    Ok(survivor)
}

/// The ordered Authors of each of these Editions; one with none has no entry.
pub(crate) async fn of_editions(
    db: &PgPool,
    editions: &[Uuid],
) -> Result<HashMap<Uuid, Vec<AuthorRef>>, ApiError> {
    let rows = sqlx::query!(
        "SELECT l.edition_id, a.id, a.name
         FROM edition_authors l JOIN authors a ON a.id = l.author_id
         WHERE l.edition_id = ANY($1)
         ORDER BY l.edition_id, l.position",
        editions,
    )
    .fetch_all(db)
    .await?;
    let mut by_edition: HashMap<Uuid, Vec<AuthorRef>> = HashMap::new();
    for row in rows {
        by_edition
            .entry(row.edition_id)
            .or_default()
            .push(AuthorRef {
                id: row.id,
                name: row.name,
            });
    }
    Ok(by_edition)
}
