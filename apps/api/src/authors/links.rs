//! Which Authors an Edition lists, and how a name finds its Author. The only
//! writer of `edition_authors`. It knows nothing of [`crate::editions`], which
//! builds on it.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    ids::{AuthorId, EditionId},
    text::{Name, fold},
};

/// The most Authors a User or an Admin may give one Edition: each new name is
/// its own insert, made while holding [`lock`].
const MAX_GIVEN: usize = crate::limits::EDITION_AUTHORS;

/// An Author as an Edition lists them.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct AuthorRef {
    pub(super) id: Uuid,
    pub(super) name: String,
}

impl AuthorRef {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

/// An Author as a User or an Admin gives them: one picked, or a new one typed.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AuthorInput {
    /// An existing Author.
    Id(Uuid),
    /// A new Author by this name, at most 500 characters, even if another
    /// Author has it. The same name typed twice in one list is one Author.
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

    pub(crate) fn name(&self) -> &str {
        self.name.as_str()
    }

    pub(crate) fn into_name(self) -> String {
        self.name.into_inner()
    }
}

/// Whether two names may be one person's, however the first names are written:
/// case, accents, dots and hyphens are ignored, a first name matches its
/// initial, and initials after it may be left out ("J.R.R. Tolkien" is "John
/// Ronald Reuel Tolkien", "Ursula Le Guin" is "Ursula K. Le Guin"). The first
/// name must match and the last word, the surname, be the same. It is not
/// transitive ("J. Smith" may be John or Jane), so a caller never picks one of
/// several matches.
pub(crate) fn may_be_one_person(one: &str, other: &str) -> bool {
    let (one, other) = (plain(one), plain(other));
    let ((one, surname), (other, other_surname)) = (parts(&one), parts(&other));
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    surname == other_surname
        && match (short.split_first(), long.split_first()) {
            (Some((first, short)), Some((other_first, long))) => {
                same_name(first, other_first) && all_but_initials(short, long)
            }
            (None, None) => true,
            _ => false,
        }
}

/// Whether two first names are equal, or one is the other's initial.
fn same_name(one: &str, other: &str) -> bool {
    let initial_of = |a: &str, b: &str| a.chars().count() == 1 && b.starts_with(a);
    one == other || initial_of(one, other) || initial_of(other, one)
}

/// Whether `long` is `short`, name for name and in order, plus initials.
fn all_but_initials(short: &[&str], long: &[&str]) -> bool {
    // `matched[n]`: the words of `long` so far can account for the first n of
    // `short`. Trying the choices one by one could take for ever.
    let mut matched = vec![false; short.len() + 1];
    matched[0] = true;
    for word in long {
        let left_out = word.chars().count() == 1;
        for n in (0..=short.len()).rev() {
            matched[n] =
                matched[n] && left_out || n > 0 && matched[n - 1] && same_name(short[n - 1], word);
        }
    }
    matched[short.len()]
}

/// [`fold`]ed, with the letters that have no accent to drop spelt out, as the
/// database's `match_key` does.
fn plain(name: &str) -> String {
    fold(name)
        .replace('œ', "oe")
        .replace('æ', "ae")
        .replace('ß', "ss")
        .replace('ø', "o")
        .replace('ł', "l")
        .replace('đ', "d")
        .replace('’', "'")
}

fn words(name: &str) -> impl DoubleEndedIterator<Item = &str> {
    name.split(|c: char| c.is_whitespace() || c == '.')
        .filter(|word| !word.is_empty())
}

/// The first names, those joined by a hyphen apart, and the surname.
fn parts(name: &str) -> (Vec<&str>, &str) {
    let mut words = words(name);
    let surname = words.next_back().unwrap_or_default();
    let first = words
        .flat_map(|word| word.split(['-', '\u{2010}']))
        .filter(|word| !word.is_empty())
        .collect();
    (first, surname)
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
/// name (the database's `match_key`, else the same but for spaces and full
/// stops; the oldest of several), then, with
/// `other_spellings`, the one Author whose name [may be the same
/// person's](may_be_one_person), else a new one. An id a merge dropped still
/// names the survivor, unless another Author has it. A namesake with another
/// Open Library or Wikidata id is someone else. A match by Wikidata id or name
/// learns the ids the Author lacks. Nobody else can hold one of those, since
/// its holder would have matched first. An Open Library match is left as it is:
/// the Wikidata id it might lack can already be another Author's.
async fn match_or_create(
    tx: &mut PgConnection,
    who: &AuthorIdentity,
    other_spellings: bool,
    now: OffsetDateTime,
) -> Result<AuthorId, ApiError> {
    let found = sqlx::query!(
        r#"WITH former AS (
             SELECT (SELECT author_id FROM author_former_ids WHERE external_id = $1) AS by_ol,
                    (SELECT author_id FROM author_former_ids WHERE external_id = $2) AS by_wikidata
         )
         SELECT id, (ol_author_id = $1 OR id = by_ol) IS TRUE AS "by_ol_id!"
         FROM authors CROSS JOIN former
         WHERE ol_author_id = $1 OR id = by_ol OR wikidata_id = $2 OR id = by_wikidata
            OR (regexp_replace(match_key, '[ .]', '', 'g')
                    = regexp_replace(match_key($3), '[ .]', '', 'g')
                AND ($1::text IS NULL OR ol_author_id IS NULL OR ol_author_id = $1)
                AND ($2::text IS NULL OR wikidata_id IS NULL OR wikidata_id = $2))
         ORDER BY (ol_author_id = $1) IS TRUE DESC, (id = by_ol) IS TRUE DESC,
                  (wikidata_id = $2) IS TRUE DESC, (id = by_wikidata) IS TRUE DESC,
                  (match_key = match_key($3)) DESC, created_at, id
         LIMIT 1"#,
        who.ol_author_id,
        who.wikidata_id,
        who.name.as_str(),
    )
    .fetch_optional(&mut *tx)
    .await?;
    let found = match found {
        None if other_spellings => sole_other_spelling(tx, who).await?.map(|id| (id, false)),
        found => found.map(|author| (author.id.into(), author.by_ol_id)),
    };
    let Some((id, by_ol_id)) = found else {
        return create(tx, who, now).await;
    };
    if !by_ol_id {
        let (ol, wikidata) = (who.ol_author_id.as_deref(), who.wikidata_id.as_deref());
        fill_ids(tx, id, ol, wikidata, now).await?;
    }
    Ok(id)
}

/// The Author whose name may be this person's, written otherwise, when only
/// one is. One with another Open Library or Wikidata id is someone else.
async fn sole_other_spelling(
    tx: &mut PgConnection,
    who: &AuthorIdentity,
) -> Result<Option<AuthorId>, ApiError> {
    let surname = words(who.name()).next_back().unwrap_or_default();
    let namesakes = sqlx::query!(
        r#"SELECT id, name FROM authors
         WHERE strpos(match_key, match_key($3)) > 0
           AND ($1::text IS NULL OR ol_author_id IS NULL OR ol_author_id = $1)
           AND ($2::text IS NULL OR wikidata_id IS NULL OR wikidata_id = $2)"#,
        who.ol_author_id,
        who.wikidata_id,
        surname,
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut same = namesakes
        .into_iter()
        .filter(|author| may_be_one_person(who.name(), &author.name));
    Ok(match (same.next(), same.next()) {
        (Some(only), None) => Some(only.id.into()),
        _ => None,
    })
}

/// Give the Author the ids they lack; one already set stays.
async fn fill_ids(
    tx: &mut PgConnection,
    author: AuthorId,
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
        author.get(),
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
) -> Result<AuthorId, ApiError> {
    let id = AuthorId::new();
    sqlx::query!(
        "INSERT INTO authors (id, name, ol_author_id, wikidata_id, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        id.get(),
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
/// `other_spellings` also lets a name join an Author who writes it otherwise,
/// for a lookup that used BnF data.
pub(crate) async fn set_by_identity(
    tx: &mut PgConnection,
    edition: EditionId,
    people: &[AuthorIdentity],
    other_spellings: bool,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let mut ids = Vec::with_capacity(people.len());
    for who in people {
        ids.push(match_or_create(tx, who, other_spellings, now).await?);
    }
    set(tx, edition, &ids).await
}

/// Make these, picked or typed, the Edition's Authors, in order. More than
/// [`MAX_GIVEN`], a blank or over-long name or an unknown id is a 422, and the
/// caller's transaction must then be dropped. Call it in the transaction that writes the Edition, after [`lock`].
pub(crate) async fn set_as_given(
    tx: &mut PgConnection,
    edition: EditionId,
    authors: &[AuthorInput],
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    if authors.len() > MAX_GIVEN {
        return Err(ApiError::Validation(format!(
            "an Edition lists at most {MAX_GIVEN} Authors"
        )));
    }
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
    let mut typed = HashMap::new();
    for author in authors {
        ids.push(match author {
            AuthorInput::Id(id) => AuthorId::from(*id),
            AuthorInput::Name(name) => {
                let name = Name::typed(name, "an Author name")?;
                match typed.entry(name.as_str().to_string()) {
                    Entry::Occupied(known) => *known.get(),
                    Entry::Vacant(new) => {
                        *new.insert(create(tx, &AuthorIdentity::named(name), now).await?)
                    }
                }
            }
        });
    }
    set(tx, edition, &ids).await
}

/// Replace the Edition's Authors with these, in order; a repeat keeps its
/// first place. The one write of an Edition's Authors.
async fn set(
    tx: &mut PgConnection,
    edition: EditionId,
    authors: &[AuthorId],
) -> Result<(), ApiError> {
    let edition = edition.get();
    let mut seen = HashSet::new();
    let authors: Vec<Uuid> = authors
        .iter()
        .filter(|a| seen.insert(**a))
        .map(|a| a.get())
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
    Ok(())
}

/// Make `into` the Author of everything `from` is, and delete `from`. An
/// Edition listing both keeps one, in the earlier place. `into` gets the ids it
/// lacks, and is still found by the others. Call it after [`lock`]. 404 unless
/// both exist.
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
    remember_ids(tx, from, into).await?;
    // Deleted before its ids are copied: each belongs to one Author at a time.
    let merged = sqlx::query!(
        "DELETE FROM authors WHERE id = $1 RETURNING ol_author_id, wikidata_id",
        from
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (ol, wikidata) = (merged.ol_author_id, merged.wikidata_id);
    fill_ids(tx, into.into(), ol.as_deref(), wikidata.as_deref(), now).await?;
    Ok(survivor)
}

/// Keep the ids that `into` will not have once `from` is merged into it, those
/// `from` was itself still found by included. Before `from` is deleted, which
/// would forget the latter.
async fn remember_ids(tx: &mut PgConnection, from: Uuid, into: Uuid) -> Result<(), ApiError> {
    sqlx::query!(
        "UPDATE author_former_ids SET author_id = $2 WHERE author_id = $1",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    // Already kept for someone, if the previous release gave it to `from`
    // during a deploy: it goes where `from` goes.
    sqlx::query!(
        "INSERT INTO author_former_ids (external_id, author_id)
         SELECT ids.gone, survivor.id
         FROM authors merged CROSS JOIN authors survivor
         CROSS JOIN LATERAL (VALUES (merged.ol_author_id, survivor.ol_author_id),
                                    (merged.wikidata_id, survivor.wikidata_id)) AS ids (gone, kept)
         WHERE merged.id = $1 AND survivor.id = $2
           AND ids.gone IS NOT NULL AND ids.kept IS NOT NULL
         ON CONFLICT (external_id) DO UPDATE SET author_id = EXCLUDED.author_id",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    // An id the survivor has, or is about to get, is no former one.
    sqlx::query!(
        "DELETE FROM author_former_ids f
         USING authors merged, authors survivor
         WHERE merged.id = $1 AND survivor.id = $2
           AND f.external_id IN (COALESCE(survivor.ol_author_id, merged.ol_author_id),
                                 COALESCE(survivor.wikidata_id, merged.wikidata_id))",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The ordered Authors of each of these Editions; one with none has no entry.
pub(crate) async fn of_editions(
    db: &mut sqlx::PgConnection,
    editions: &[Uuid],
) -> Result<HashMap<Uuid, Vec<AuthorRef>>, ApiError> {
    let rows = sqlx::query!(
        "SELECT l.edition_id, a.id, a.name
         FROM edition_authors l JOIN authors a ON a.id = l.author_id
         WHERE l.edition_id = ANY($1)
         ORDER BY l.edition_id, l.position",
        editions,
    )
    .fetch_all(&mut *db)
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
