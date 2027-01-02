//! Editions: a specific published version of a book.
//!
//! Every User sees every Edition (ADR 0019). Most come from a provider; a
//! manual one is typed in by a User, for a book no provider knows. It behaves
//! like any other, except that its ISBN is optional and an Admin may change it.

pub(crate) mod audible;
pub(crate) mod manual;

use std::{collections::HashMap, fmt};

use axum::extract::State;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, Unexpected, Visitor},
};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser},
    authors::links::{self, AuthorIdentity, AuthorInput, AuthorRef},
    day::Day,
    error::{ApiError, Problem, taken},
    extract::{Json, Patch, Path, Query},
    ids::{EditionId, UserId},
    isbn::Isbn13,
    series::{
        memberships::{self, SeriesMembership},
        seed::{self, SeriesSeed},
    },
    state::AppState,
    text, typeahead,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Format {
    Physical,
    Ebook,
    Audio,
}

impl Format {
    /// Every Format, in the order they are listed in.
    pub(crate) const ALL: [Self; 3] = [Self::Physical, Self::Ebook, Self::Audio];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Source {
    OpenLibrary,
    Google,
    Manual,
    Bnf,
    /// Brought in from an Audible export.
    Audible,
}

/// An Edition's descriptive metadata.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Edition {
    id: Uuid,
    title: String,
    /// In the order the book lists them.
    authors: Vec<AuthorRef>,
    /// The Series it is in, by Series name.
    series: Vec<SeriesMembership>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code.
    language: Option<String>,
    format: Format,
    /// The Length in pages, when known, whatever the Format.
    page_count: Option<i32>,
    /// The Length in chapters, when known.
    chapter_count: Option<i32>,
    /// The Length in minutes of audio at 1x speed, when known.
    duration_minutes: Option<i32>,
    /// The ISBN-13, if it has one.
    isbn13: Option<String>,
    source: Source,
    /// Typed in by a User rather than supplied by a provider.
    is_manual: bool,
    /// Brought in from an Audible export, which is not typing it in.
    from_audible: bool,
    /// An Admin corrected this shared Edition; refreshes must keep it.
    admin_locked: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    fetched_at: Option<OffsetDateTime>,
    /// The day data was retrieved from the BnF, `YYYY-MM-DD`; null when none
    /// of it is from there. It may be set whatever the source.
    #[schema(value_type = Option<String>, format = Date)]
    bnf_retrieved_on: Option<Day>,
}

/// An Edition as the public blog shows it: what a reader without a Session
/// gets, and no more.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub(crate) struct EditionCard {
    id: Uuid,
    title: String,
    /// In the order the book lists them.
    authors: Vec<AuthorRef>,
    /// The Series it is in, by Series name.
    series: Vec<SeriesMembership>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// The day data was retrieved from the BnF, `YYYY-MM-DD`; null when none
    /// of it is from there. Its licence asks for the source and this date to
    /// be named wherever the data is shown.
    #[schema(value_type = Option<String>, format = Date)]
    bnf_retrieved_on: Option<Day>,
}

impl From<Edition> for EditionCard {
    fn from(edition: Edition) -> Self {
        Self {
            id: edition.id,
            title: edition.title,
            authors: edition.authors,
            series: edition.series,
            cover_url: edition.cover_url,
            publication_year: edition.publication_year,
            bnf_retrieved_on: edition.bnf_retrieved_on,
        }
    }
}

impl Edition {
    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn id(&self) -> Uuid {
        self.id
    }

    pub(crate) fn publication_year(&self) -> Option<i32> {
        self.publication_year
    }

    /// In the order the book lists them.
    pub(crate) fn author_names(&self) -> impl Iterator<Item = &str> {
        self.authors.iter().map(AuthorRef::name)
    }
}

/// An Edition as its table holds it. Only [`by_ids`] turns one into an [`Edition`].
struct EditionRow {
    id: Uuid,
    title: String,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    language: Option<String>,
    format: Format,
    page_count: Option<i32>,
    chapter_count: Option<i32>,
    duration_minutes: Option<i32>,
    isbn13: Option<String>,
    source: Source,
    is_manual: bool,
    from_audible: bool,
    admin_locked: bool,
    fetched_at: Option<OffsetDateTime>,
    bnf_retrieved_on: Option<Day>,
}

/// `query_as!(EditionRow, ..)` with `$filter` after the table: the one column
/// list of an Edition.
macro_rules! edition_query {
    ($filter:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            EditionRow,
            r#"SELECT id, title, cover_url, publication_year, language,
                      format AS "format: Format",
                      page_count, chapter_count, duration_minutes,
                      isbn13,
                      source AS "source: Source",
                      source IN ('manual', 'audible') AS "is_manual!",
                      asin IS NOT NULL AS "from_audible!",
                      admin_locked, fetched_at,
                      bnf_retrieved_on AS "bnf_retrieved_on: Day"
               FROM editions "#
                + $filter,
            $($arg),*
        )
    };
}

/// What a provider knows about one ISBN, ready to become a shared Edition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub(crate) source: Source,
    pub(crate) title: Title,
    pub(crate) authors: Vec<AuthorIdentity>,
    /// Where the provider says it sits; only a new Edition takes them.
    pub(crate) series: Vec<SeriesSeed>,
    pub(crate) cover_url: Option<CoverUrl>,
    pub(crate) publication_year: Option<Year>,
    pub(crate) language: Option<Language>,
    pub(crate) format: Format,
    pub(crate) page_count: Option<PageCount>,
    /// Set when any of this is from the BnF, whose licence asks for the date.
    pub(crate) bnf_retrieved_on: Option<Day>,
}

/// Save a provider's answer as the shared Edition of `isbn`, and return
/// that Edition. Insert-or-ignore then re-read, so simultaneous scans of a new
/// ISBN both succeed and share one row; an existing row (possibly
/// Admin-locked) wins.
pub(crate) async fn insert_shared(
    db: &sqlx::PgPool,
    isbn: &Isbn13,
    c: &Candidate,
    added_by: UserId,
    now: OffsetDateTime,
) -> Result<Edition, ApiError> {
    let id = EditionId::new();
    let mut tx = db.begin().await?;
    links::lock(&mut tx).await?;
    let inserted = sqlx::query!(
        r#"INSERT INTO editions
             (id, title, cover_url, publication_year, language, format,
              isbn13, source, fetched_at, created_at, page_count, bnf_retrieved_on)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9, $10, $11)
           ON CONFLICT (isbn13) DO NOTHING"#,
        id.get(),
        &c.title as &Title,
        &c.cover_url as &Option<CoverUrl>,
        c.publication_year as Option<Year>,
        &c.language as &Option<Language>,
        c.format as Format,
        isbn as &Isbn13,
        c.source as Source,
        now,
        c.page_count.map(|v| v.0),
        c.bnf_retrieved_on as Option<Day>,
    )
    .execute(&mut *tx)
    .await?;
    // Only the scan that creates the Edition writes what hangs off it.
    if inserted.rows_affected() == 1 {
        // The BnF writes first names in full where others write initials.
        let other_spellings = c.bnf_retrieved_on.is_some();
        links::set_by_identity(&mut tx, id, &c.authors, other_spellings, now).await?;
        seed::apply(&mut tx, id, &c.series, added_by, now).await?;
    }
    let edition = by_isbn(&mut tx, isbn)
        .await?
        .ok_or_else(|| anyhow::anyhow!("shared edition missing after upsert"))?;
    tx.commit().await?;
    Ok(edition)
}

/// Every one of these Editions, by id: the one place an [`Edition`] is built,
/// so what it carries beyond its row is fetched here, for all ids at once. It
/// reads on the caller's connection, so a writer loads before it commits.
pub(crate) async fn by_ids(
    db: &mut sqlx::PgConnection,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Edition>, ApiError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = edition_query!("WHERE id = ANY($1)", ids)
        .fetch_all(&mut *db)
        .await?;
    let mut authors = links::of_editions(&mut *db, ids).await?;
    let mut series = memberships::of_editions(&mut *db, ids).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let edition = Edition {
                id: row.id,
                title: row.title,
                authors: authors.remove(&row.id).unwrap_or_default(),
                series: series.remove(&row.id).unwrap_or_default(),
                cover_url: row.cover_url,
                publication_year: row.publication_year,
                language: row.language,
                format: row.format,
                page_count: row.page_count,
                chapter_count: row.chapter_count,
                duration_minutes: row.duration_minutes,
                isbn13: row.isbn13,
                source: row.source,
                is_manual: row.is_manual,
                from_audible: row.from_audible,
                admin_locked: row.admin_locked,
                fetched_at: row.fetched_at,
                bnf_retrieved_on: row.bnf_retrieved_on,
            };
            (edition.id, edition)
        })
        .collect())
}

/// [`by_ids`] for one Edition.
async fn by_id(db: &mut sqlx::PgConnection, id: Uuid) -> Result<Option<Edition>, ApiError> {
    Ok(by_ids(db, &[id]).await?.remove(&id))
}

/// The Edition a write has just stored.
pub(crate) async fn stored(
    db: &mut sqlx::PgConnection,
    id: EditionId,
) -> Result<Edition, ApiError> {
    by_id(db, id.get())
        .await?
        .ok_or_else(|| anyhow::anyhow!("edition missing after write").into())
}

/// [`by_id`] for the id a search came to, if it came to one.
async fn by_found_id(
    db: &mut sqlx::PgConnection,
    id: Option<Uuid>,
) -> Result<Option<Edition>, ApiError> {
    let Some(id) = id else {
        return Ok(None);
    };
    by_id(db, id).await
}

/// An ISBN names one Edition.
const ISBN_KEY: &str = "editions_isbn13_key";
const ISBN_TAKEN: &str = "another Edition already has this ISBN";

/// The Edition of an ISBN-13.
pub(crate) async fn by_isbn(
    db: &mut sqlx::PgConnection,
    isbn: &Isbn13,
) -> Result<Option<Edition>, ApiError> {
    let id = sqlx::query_scalar!("SELECT id FROM editions WHERE isbn13 = $1", isbn as &Isbn13)
        .fetch_optional(&mut *db)
        .await?;
    by_found_id(db, id).await
}

impl Edition {
    pub fn source(&self) -> Source {
        self.source
    }
}

// ---- Field values ------------------------------------------------------------
//
// One parser per Edition field invariant, shared by manual create, the Admin
// correction and the provider adapters, and matching the table's CHECKs, so
// no source can store a value the database would refuse.

/// A title as typed or as a provider gave it: trimmed, not blank, at most 500
/// characters.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Title(String);

impl Title {
    const MAX_CHARS: usize = crate::limits::TITLE_CHARS;

    /// What a person typed: too long is refused.
    fn parse(raw: &str) -> Option<Self> {
        text::typed(raw, Self::MAX_CHARS).map(Self)
    }

    /// What a provider answered: too long is cut short.
    pub(crate) fn truncated(raw: &str) -> Option<Self> {
        text::provided(raw, Self::MAX_CHARS).map(Self)
    }

    pub(crate) fn into_inner(self) -> String {
        self.0
    }
}

/// An absolute https cover URL of at most 2048 bytes, stored and
/// rendered as-is.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct CoverUrl(String);

impl CoverUrl {
    const MAX_LEN: usize = crate::limits::COVER_URL_BYTES;

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        let ok = raw.len() <= Self::MAX_LEN
            && url::Url::parse(raw).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some());
        ok.then(|| Self(raw.to_string()))
    }

    pub(crate) fn into_inner(self) -> String {
        self.0
    }
}

/// A 3-letter lowercase language code (`eng`, `fre`).
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Language(String);

impl Language {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        (raw.len() == 3 && raw.bytes().all(|b| b.is_ascii_lowercase()))
            .then(|| Self(raw.to_string()))
    }

    pub(crate) fn into_inner(self) -> String {
        self.0
    }
}

/// A publication year, 1 to 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Year(i32);

impl Year {
    pub(crate) fn new(year: i32) -> Option<Self> {
        (1..=9999).contains(&year).then_some(Self(year))
    }

    pub(crate) fn get(self) -> i32 {
        self.0
    }
}

/// A number of pages, chapters or minutes, from 1 to `MAX`. Anything else in
/// the body is refused as it is read, so the 422 names the field (from its
/// path) and the bound (from here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LengthValue<const MAX: i32>(i32);

impl<const MAX: i32> LengthValue<MAX> {
    pub(crate) const MAX: i32 = MAX;

    fn new(n: i64) -> Option<Self> {
        let n = i32::try_from(n).ok()?;
        (1..=MAX).contains(&n).then_some(Self(n))
    }

    /// What a provider answered: anything but a whole number in range is
    /// dropped.
    pub(crate) fn provided(raw: &serde_json::Value) -> Option<Self> {
        raw.as_i64().and_then(Self::new)
    }
}

impl<'de, const MAX: i32> Deserialize<'de> for LengthValue<MAX> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Whole<const MAX: i32>;

        impl<const MAX: i32> Visitor<'_> for Whole<MAX> {
            type Value = LengthValue<MAX>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "a whole number from 1 to {MAX}")
            }

            fn visit_i64<E: de::Error>(self, n: i64) -> Result<Self::Value, E> {
                LengthValue::new(n).ok_or_else(|| E::invalid_value(Unexpected::Signed(n), &self))
            }

            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Self::Value, E> {
                match i64::try_from(n) {
                    Ok(n) => self.visit_i64(n),
                    Err(_) => Err(E::invalid_value(Unexpected::Unsigned(n), &self)),
                }
            }
        }

        d.deserialize_i64(Whole)
    }
}

/// As the table's CHECKs have them.
pub(crate) type PageCount = LengthValue<{ crate::limits::PAGES }>;
pub(crate) type ChapterCount = LengthValue<{ crate::limits::CHAPTERS }>;
pub(crate) type DurationMinutes = LengthValue<{ crate::limits::MINUTES }>;

/// The Length an Edition holds, each part possibly unknown.
#[derive(Clone, Copy)]
pub(crate) struct Length {
    pub(crate) page_count: Option<i32>,
    pub(crate) chapter_count: Option<i32>,
    pub(crate) duration_minutes: Option<i32>,
}

/// A change to an Edition's Length.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct LengthChange {
    /// Pages.
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    page_count: Patch<PageCount>,
    /// Chapters.
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 10_000)]
    chapter_count: Patch<ChapterCount>,
    /// Minutes of audio at 1x speed.
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    duration_minutes: Patch<DurationMinutes>,
}

/// Fill the Length of an Edition, inside the caller's transaction; 404 if there
/// is none. It only takes what it lacks: a field already set keeps its value,
/// and of two fills at once the first wins. Not a correction, so
/// `admin_locked` stays.
pub(crate) async fn fill_length(
    conn: &mut PgConnection,
    id: EditionId,
    change: &LengthChange,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let done = sqlx::query!(
        "UPDATE editions SET
             page_count = COALESCE(page_count, $2),
             chapter_count = COALESCE(chapter_count, $3),
             duration_minutes = COALESCE(duration_minutes, $4),
             updated_at = $5
         WHERE id = $1",
        id.get(),
        change.page_count.as_value().map(|v| v.0),
        change.chapter_count.as_value().map(|v| v.0),
        change.duration_minutes.as_value().map(|v| v.0),
        now,
    )
    .execute(conn)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// Fill in an Edition's Length.
///
/// Each field is written only while it is unknown: one already set keeps its
/// value, with no error, and only an Admin changes it (through the
/// correction). Absent fields stay.
#[utoipa::path(
    post,
    operation_id = "fill_edition_length",
    path = "/editions/{id}/length",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = LengthChange,
    responses(
        (status = 200, description = "The Edition with the Length it now holds", body = Edition),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A value that is not a whole number within its bound", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn fill(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<LengthChange>,
) -> Result<Json<Edition>, ApiError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    fill_length(&mut tx, id, &input, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(edition))
}

/// Parse an optional field, or answer 422 with `message`.
fn field<T>(
    raw: Option<&str>,
    parse: impl Fn(&str) -> Option<T>,
    message: &str,
) -> Result<Option<T>, ApiError> {
    raw.map(|r| parse(r).ok_or_else(|| ApiError::Validation(message.into())))
        .transpose()
}

fn title_rule() -> String {
    format!("title must be 1 to {} characters", Title::MAX_CHARS)
}

fn cover_url(raw: Option<&str>) -> Result<Option<CoverUrl>, ApiError> {
    field(
        raw,
        CoverUrl::parse,
        "cover_url must be an https URL of at most 2048 bytes",
    )
}

pub(crate) fn language(raw: Option<&str>) -> Result<Option<Language>, ApiError> {
    field(
        raw,
        Language::parse,
        "language must be a 3-letter lowercase code",
    )
}

fn year(raw: Option<i32>) -> Result<Option<Year>, ApiError> {
    raw.map(|y| {
        Year::new(y)
            .ok_or_else(|| ApiError::Validation("publication_year must be 1 to 9999".into()))
    })
    .transpose()
}

/// The usual 404 unless there is such an Edition.
pub(crate) async fn require(db: &sqlx::PgPool, id: EditionId) -> Result<(), ApiError> {
    sqlx::query_scalar!("SELECT id FROM editions WHERE id = $1", id.get())
        .fetch_optional(db)
        .await?
        .map(|_| ())
        .ok_or(ApiError::NotFound)
}

/// What [`listed`] sorts by, before the title ignoring case and accents, then
/// the title, then the id.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The publication year, unknown last.
    Year,
    /// Nothing more.
    Title,
}

/// Those of `ids` that are Editions, in `order`, the first `most` of them when
/// given: what an answer that lists Editions reads.
pub(crate) async fn listed(
    db: &mut sqlx::PgConnection,
    ids: &[Uuid],
    order: Order,
    most: Option<usize>,
) -> Result<Vec<Edition>, ApiError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let sorted = sqlx::query_scalar!(
        "SELECT id FROM editions WHERE id = ANY($1)
         ORDER BY CASE WHEN $2 THEN publication_year END NULLS LAST,
                  match_key, title, id
         LIMIT $3",
        ids,
        order == Order::Year,
        most.map(|most| i64::try_from(most).unwrap_or(i64::MAX))
    )
    .fetch_all(&mut *db)
    .await?;
    let mut editions = by_ids(db, &sorted).await?;
    Ok(sorted.iter().filter_map(|id| editions.remove(id)).collect())
}

/// The Editions a typed search finds, in no order: those of an ISBN-10 or
/// ISBN-13, or those whose title and Author names hold every word, ignoring
/// case and accents. Punctuation parts words and is never required.
pub(crate) async fn search(db: &sqlx::PgPool, typed: &str) -> Result<Vec<Uuid>, ApiError> {
    if let Some(isbn) = Isbn13::parse(typed) {
        let found = sqlx::query_scalar!(
            "SELECT id FROM editions WHERE isbn13 = $1",
            &isbn as &Isbn13
        )
        .fetch_all(db)
        .await?;
        return Ok(found);
    }
    // Accents typed apart from their letter stay with it.
    let parts = |c: char| !(c.is_alphanumeric() || ('\u{300}'..='\u{36f}').contains(&c));
    let words: Vec<String> = typed.split(parts).map(str::to_owned).collect();
    // What nothing is left of would be in every title.
    let mut keys = typeahead::keys(db, &words).await?;
    keys.retain(|key| !key.is_empty());
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_scalar!(
        "SELECT e.id FROM editions e
         WHERE NOT EXISTS (
           SELECT 1 FROM unnest($1::text[]) AS word
           WHERE strpos(e.match_key, word) = 0
             AND NOT EXISTS (
               SELECT 1 FROM edition_authors ea JOIN authors a ON a.id = ea.author_id
               WHERE ea.edition_id = e.id AND strpos(a.match_key, word) > 0))",
        &keys
    )
    .fetch_all(db)
    .await?)
}

/// The most Editions a search answers with.
pub(crate) const MOST_FOUND: usize = 50;

/// `?q=`, the text a search of Editions was given.
#[derive(Deserialize)]
pub(crate) struct Search {
    pub(crate) q: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct FoundEditions {
    /// By title, ignoring case and accents.
    editions: Vec<Edition>,
    /// Whether more Editions match than are listed.
    more: bool,
}

/// Search every Edition.
///
/// The Editions the text finds, whether or not anyone has them. An ISBN-10 or
/// ISBN-13 finds that Edition; other text finds those whose title and Author
/// names hold every word, ignoring case and accents. At most 50 Editions; blank
/// text finds none.
#[utoipa::path(
    get,
    operation_id = "search_editions",
    path = "/editions",
    tag = "editions",
    params(("q" = String, Query, description = "Title, Author or ISBN")),
    responses(
        (status = 200, description = "The Editions found, and whether there are more", body = FoundEditions),
    )
)]
pub(crate) async fn search_editions(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(Search { q }): Query<Search>,
) -> Result<Json<FoundEditions>, ApiError> {
    let found = search(&state.db, &q).await?;
    let more = found.len() > MOST_FOUND;
    let editions = listed(
        &mut *state.db.acquire().await?,
        &found,
        Order::Title,
        Some(MOST_FOUND),
    )
    .await?;
    Ok(Json(FoundEditions { editions, more }))
}

/// Get an Edition.
///
/// Any Edition, one a User typed in included.
#[utoipa::path(
    get,
    operation_id = "get_edition",
    path = "/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "The Edition", body = Edition),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<Edition>, ApiError> {
    by_id(&mut *state.db.acquire().await?, id.get())
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// An Admin's correction. Absent fields stay; `null` clears the optional ones.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CorrectEdition {
    /// At most 500 characters. Cannot be cleared: an explicit null is a 422.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    title: Patch<String>,
    /// Replaces them all, in this order; absent keeps them. At most 50.
    #[schema(max_items = 50)]
    authors: Option<Vec<AuthorInput>>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    cover_url: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>)]
    publication_year: Patch<i32>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    language: Patch<String>,
    format: Option<Format>,
    /// ISBN-13 or ISBN-10 (hyphens allowed), stored as ISBN-13. A manual
    /// Edition only: a provider's is identified by its own.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    isbn13: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    page_count: Patch<PageCount>,
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 10_000)]
    chapter_count: Patch<ChapterCount>,
    #[serde(default)]
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    duration_minutes: Patch<DurationMinutes>,
}

/// Correct an Edition (Admin).
///
/// Fixes metadata for everyone and sets `admin_locked`, so a later refresh
/// keeps the correction. Users cannot edit Editions.
#[utoipa::path(
    patch,
    operation_id = "correct_edition",
    path = "/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = CorrectEdition,
    responses(
        (status = 200, description = "The corrected Edition", body = Edition),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another Edition has this ISBN", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid field, the ISBN of a provider's Edition, more than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn correct(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<CorrectEdition>,
) -> Result<Json<Edition>, ApiError> {
    let new_title = field(
        input.title.required("title")?.as_deref(),
        Title::parse,
        &title_rule(),
    )?;
    let new_cover = cover_url(input.cover_url.as_value().map(String::as_str))?;
    let new_year = year(input.publication_year.as_value().copied())?;
    let new_language = language(input.language.as_value().map(String::as_str))?;
    let new_isbn = field(
        input.isbn13.as_value().map(String::as_str),
        Isbn13::parse,
        &format!("isbn13 must be {}", Isbn13::EXPECTED),
    )?;
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    if input.authors.is_some() {
        links::lock(&mut tx).await?;
    }
    if input.isbn13.is_given() {
        let manual = sqlx::query_scalar!(
            r#"SELECT source IN ('manual', 'audible') AS "manual!" FROM editions WHERE id = $1"#,
            id.get()
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
        if !manual {
            return Err(ApiError::Validation(
                "only a manual Edition's isbn13 can be changed".into(),
            ));
        }
    }
    let done = sqlx::query!(
        r#"UPDATE editions SET
               title = COALESCE($2, title),
               cover_url = CASE WHEN $3 THEN $4 ELSE cover_url END,
               publication_year = CASE WHEN $5 THEN $6 ELSE publication_year END,
               language = CASE WHEN $7 THEN $8 ELSE language END,
               format = COALESCE($9, format),
               admin_locked = true,
               updated_at = $10,
               page_count = CASE WHEN $11 THEN $12 ELSE page_count END,
               chapter_count = CASE WHEN $13 THEN $14 ELSE chapter_count END,
               duration_minutes = CASE WHEN $15 THEN $16 ELSE duration_minutes END,
               isbn13 = CASE WHEN $17 THEN $18 ELSE isbn13 END
           WHERE id = $1"#,
        id.get(),
        new_title as Option<Title>,
        input.cover_url.is_given(),
        new_cover as Option<CoverUrl>,
        input.publication_year.is_given(),
        new_year as Option<Year>,
        input.language.is_given(),
        new_language as Option<Language>,
        input.format as Option<Format>,
        now,
        input.page_count.is_given(),
        input.page_count.as_value().map(|v| v.0),
        input.chapter_count.is_given(),
        input.chapter_count.as_value().map(|v| v.0),
        input.duration_minutes.is_given(),
        input.duration_minutes.as_value().map(|v| v.0),
        input.isbn13.is_given(),
        new_isbn as Option<Isbn13>,
    )
    .execute(&mut *tx)
    .await
    .map_err(taken(ISBN_KEY, ISBN_TAKEN))?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    if let Some(authors) = &input.authors {
        links::set_as_given(&mut tx, id, authors, now).await?;
    }
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(edition))
}
