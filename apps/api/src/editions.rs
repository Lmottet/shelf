//! Editions: a specific published version of a book.
//!
//! Shared Editions (from a provider, later) are visible to every User and only
//! an Admin can correct them. Manual Editions belong to the User who created
//! them: nobody else can find or add them, viewers of a visible Library see
//! them without their ISBN, and that ISBN lives in `manual_isbn13` so it
//! never occupies the shared ISBN slot.

use std::{collections::HashMap, fmt};

use axum::{extract::State, http::StatusCode};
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
    error::{ApiError, Problem},
    extract::{Json, Patch, Path},
    ids::{EditionId, UserId},
    isbn::Isbn13,
    series::{
        memberships::{self, SeriesMembership},
        seed::{self, SeriesSeed},
    },
    state::AppState,
    text,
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
    /// The ISBN-13: the shared one, or a manual Edition's own (shown to its
    /// creator only; null in another User's view of a Library).
    isbn13: Option<String>,
    source: Source,
    /// Created by one User. Others never find or add it; they only see it
    /// inside that User's visible Library, without its ISBN.
    is_manual: bool,
    /// An Admin corrected this shared Edition; refreshes must keep it.
    admin_locked: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    fetched_at: Option<OffsetDateTime>,
}

impl Edition {
    /// The Edition as a viewer of its owner's Library sees it: a manual
    /// Edition's ISBN is its creator's private data.
    pub(crate) fn for_viewer(mut self) -> Self {
        if self.is_manual {
            self.isbn13 = None;
        }
        self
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
    admin_locked: bool,
    fetched_at: Option<OffsetDateTime>,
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
                      COALESCE(isbn13, manual_isbn13) AS isbn13,
                      source AS "source: Source",
                      created_by IS NOT NULL AS "is_manual!",
                      admin_locked, fetched_at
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
              isbn13, source, fetched_at, created_at, page_count)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9, $10)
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
    )
    .execute(&mut *tx)
    .await?;
    // Only the scan that creates the Edition writes what hangs off it.
    if inserted.rows_affected() == 1 {
        links::set_by_identity(&mut tx, id, &c.authors, now).await?;
        seed::apply(&mut tx, id, &c.series, added_by, now).await?;
    }
    let edition = shared_by_isbn(&mut tx, isbn)
        .await?
        .ok_or_else(|| anyhow::anyhow!("shared edition missing after upsert"))?;
    tx.commit().await?;
    Ok(edition)
}

/// Every one of these Editions, by id: the one place an [`Edition`] is built,
/// so what it carries beyond its row is fetched here, for all ids at once. It
/// reads from the pool: a writer commits before loading. Who may see them is
/// the caller's call; for another User's eyes, pass each through
/// [`Edition::for_viewer`].
pub(crate) async fn by_ids(
    db: &mut sqlx::PgConnection,
    ids: &[Uuid],
) -> Result<HashMap<Uuid, Edition>, ApiError> {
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
                admin_locked: row.admin_locked,
                fetched_at: row.fetched_at,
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

/// The shared Edition for an ISBN-13.
pub(crate) async fn shared_by_isbn(
    db: &mut sqlx::PgConnection,
    isbn: &Isbn13,
) -> Result<Option<Edition>, ApiError> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM editions WHERE isbn13 = $1 AND created_by IS NULL",
        isbn as &Isbn13
    )
    .fetch_optional(&mut *db)
    .await?;
    by_found_id(db, id).await
}

/// This User's newest manual Edition for an ISBN-13.
pub(crate) async fn manual_by_isbn(
    db: &mut sqlx::PgConnection,
    user: UserId,
    isbn: &Isbn13,
) -> Result<Option<Edition>, ApiError> {
    let id = sqlx::query_scalar!(
        "SELECT id FROM editions WHERE manual_isbn13 = $1 AND created_by = $2
         ORDER BY created_at DESC LIMIT 1",
        isbn as &Isbn13,
        user.get()
    )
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
    const MAX_CHARS: usize = 500;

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
    const MAX_LEN: usize = 2048;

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
pub(crate) type PageCount = LengthValue<100_000>;
pub(crate) type ChapterCount = LengthValue<10_000>;
pub(crate) type DurationMinutes = LengthValue<100_000>;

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

/// Fill the Length of an Edition `user` may see, inside the caller's
/// transaction; 404 for any other. A shared Edition only takes what it lacks:
/// a field already set keeps its value, and of two fills at once the first
/// wins. The User's own manual Edition takes every field named, `null`
/// clearing it. Not a correction, so `admin_locked` stays.
pub(crate) async fn fill_length(
    conn: &mut PgConnection,
    user: UserId,
    id: EditionId,
    change: &LengthChange,
    now: OffsetDateTime,
) -> Result<(), ApiError> {
    let done = sqlx::query!(
        "UPDATE editions SET
             page_count = CASE WHEN created_by IS NULL THEN COALESCE(page_count, $3)
                               WHEN $4 THEN $3 ELSE page_count END,
             chapter_count = CASE WHEN created_by IS NULL THEN COALESCE(chapter_count, $5)
                                  WHEN $6 THEN $5 ELSE chapter_count END,
             duration_minutes = CASE WHEN created_by IS NULL THEN COALESCE(duration_minutes, $7)
                                     WHEN $8 THEN $7 ELSE duration_minutes END,
             updated_at = $9
         WHERE id = $1 AND (created_by IS NULL OR created_by = $2)",
        id.get(),
        user.get(),
        change.page_count.as_value().map(|v| v.0),
        change.page_count.is_given(),
        change.chapter_count.as_value().map(|v| v.0),
        change.chapter_count.is_given(),
        change.duration_minutes.as_value().map(|v| v.0),
        change.duration_minutes.is_given(),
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
/// On a shared Edition each field is written only while it is unknown: one
/// already set keeps its value, with no error, and only an Admin changes it
/// (through the correction). On your own manual Edition the fields overwrite,
/// and `null` clears one. Absent fields stay.
#[utoipa::path(
    post,
    operation_id = "fill_edition_length",
    path = "/editions/{id}/length",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = LengthChange,
    responses(
        (status = 200, description = "The Edition with the Length it now holds", body = Edition),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A value that is not a whole number within its bound", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn fill(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<LengthChange>,
) -> Result<Json<Edition>, ApiError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    fill_length(&mut tx, user.id, id, &input, now).await?;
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

/// A manual Edition, private to you.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateManualEdition {
    /// At most 500 characters.
    title: String,
    /// In the order the book lists them; a repeated Author keeps their first
    /// place. At most 50, and a typed name is at most 500 characters.
    #[serde(default)]
    #[schema(max_items = 50)]
    authors: Vec<AuthorInput>,
    cover_url: Option<String>,
    publication_year: Option<i32>,
    /// 3-letter language code, e.g. `eng`.
    language: Option<String>,
    format: Format,
    /// The Length in pages, if you know it.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    page_count: Option<PageCount>,
    /// The Length in chapters.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 10_000)]
    chapter_count: Option<ChapterCount>,
    /// The Length in minutes of audio at 1x speed.
    #[schema(value_type = Option<i32>, minimum = 1, maximum = 100_000)]
    duration_minutes: Option<DurationMinutes>,
    /// Optional ISBN you know, as ISBN-13 or ISBN-10 (hyphens allowed); stored
    /// as ISBN-13, kept apart from the shared catalogue.
    isbn13: Option<String>,
}

/// Create a manual Edition.
///
/// For ebooks, audiobooks and books no provider knows. Only you can find and
/// add it; other Users see it only inside your Library when that is visible,
/// and never its ISBN. A given ISBN-13 is stored on the manual Edition only and never
/// blocks anyone else's lookup of that ISBN.
#[utoipa::path(
    post,
    operation_id = "create_edition",
    path = "/editions",
    tag = "editions",
    request_body = CreateManualEdition,
    responses(
        (status = 201, description = "The new manual Edition", body = Edition),
        (status = 422, description = "Invalid title, year, language, ISBN-13 or Length, more than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create_manual(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<CreateManualEdition>,
) -> Result<(StatusCode, Json<Edition>), ApiError> {
    let title = Title::parse(&input.title).ok_or_else(|| ApiError::Validation(title_rule()))?;
    let cover_url = cover_url(input.cover_url.as_deref())?;
    let publication_year = year(input.publication_year)?;
    let language = language(input.language.as_deref())?;
    let isbn13 = field(
        input.isbn13.as_deref(),
        Isbn13::parse,
        &format!("isbn13 must be {}", Isbn13::EXPECTED),
    )?;
    let id = EditionId::new();
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    sqlx::query!(
        "INSERT INTO editions
             (id, title, cover_url, publication_year, language, format,
              manual_isbn13, source, created_by, created_at,
              page_count, chapter_count, duration_minutes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'manual', $8, $9, $10, $11, $12)",
        id.get(),
        title as Title,
        cover_url as Option<CoverUrl>,
        publication_year as Option<Year>,
        language as Option<Language>,
        input.format as Format,
        isbn13 as Option<Isbn13>,
        user.id.get(),
        now,
        input.page_count.map(|v| v.0),
        input.chapter_count.map(|v| v.0),
        input.duration_minutes.map(|v| v.0),
    )
    .execute(&mut *tx)
    .await?;
    links::set_as_given(&mut tx, id, &input.authors, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(edition)))
}

/// What [`visible`] says of an Edition the viewer may see.
pub(crate) struct Visible {
    /// The viewer's own manual Edition, which nobody else can hold.
    pub(crate) is_manual: bool,
}

/// The usual 404 unless `viewer` may see this Edition: any shared one, or their
/// own manual one.
pub(crate) async fn visible(
    db: &sqlx::PgPool,
    viewer: UserId,
    id: EditionId,
) -> Result<Visible, ApiError> {
    seen_by(db, viewer, &[id.get()])
        .await?
        .pop()
        .map(|(_, visible)| visible)
        .ok_or(ApiError::NotFound)
}

/// [`visible`] for a caller that only needs the check.
pub(crate) async fn require_visible(
    db: &sqlx::PgPool,
    viewer: UserId,
    id: EditionId,
) -> Result<(), ApiError> {
    visible(db, viewer, id).await.map(|_| ())
}

/// [`visible`] for many: those of `ids` the viewer may see, by publication year
/// (unknown last), then title, then id.
pub(crate) async fn visible_in_order(
    db: &sqlx::PgPool,
    viewer: UserId,
    ids: &[Uuid],
) -> Result<Vec<Uuid>, ApiError> {
    let seen = seen_by(db, viewer, ids).await?;
    Ok(seen.into_iter().map(|(id, _)| id).collect())
}

/// The one rule behind [`visible`] and [`visible_in_order`], in the latter's
/// order.
async fn seen_by(
    db: &sqlx::PgPool,
    viewer: UserId,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, Visible)>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT id, created_by IS NOT NULL AS "is_manual!" FROM editions
           WHERE id = ANY($1) AND (created_by IS NULL OR created_by = $2)
           ORDER BY publication_year NULLS LAST, match_key(title), title, id"#,
        ids,
        viewer.get()
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.id,
                Visible {
                    is_manual: r.is_manual,
                },
            )
        })
        .collect())
}

/// Get an Edition.
///
/// Shared Editions and your own manual Editions. Another User's manual
/// Edition answers 404, for Admins too.
#[utoipa::path(
    get,
    operation_id = "get_edition",
    path = "/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "The Edition", body = Edition),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<Edition>, ApiError> {
    require_visible(&state.db, user.id, id).await?;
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

/// Correct a shared Edition (Admin).
///
/// Fixes metadata for everyone and sets `admin_locked`, so a later refresh
/// keeps the correction. Users cannot edit shared Editions, and manual
/// Editions are not an Admin's to edit (404).
#[utoipa::path(
    patch,
    operation_id = "correct_edition",
    path = "/editions/{id}",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = CorrectEdition,
    responses(
        (status = 200, description = "The corrected Edition", body = Edition),
        (status = 404, description = "No such shared Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid field, more than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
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
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    if input.authors.is_some() {
        links::lock(&mut tx).await?;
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
               duration_minutes = CASE WHEN $15 THEN $16 ELSE duration_minutes END
           WHERE id = $1 AND created_by IS NULL"#,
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
    )
    .execute(&mut *tx)
    .await?;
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

/// The Authors of a manual Edition.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditionAuthors {
    /// All of them, in the order the book lists them; a repeated Author keeps
    /// their first place. At most 50.
    #[schema(max_items = 50)]
    authors: Vec<AuthorInput>,
}

/// Set the Authors of your manual Edition.
///
/// Replaces them all. Only for your own manual Editions: the Authors of a
/// shared Edition change through the Admin correction.
#[utoipa::path(
    put,
    operation_id = "set_edition_authors",
    path = "/editions/{id}/authors",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    request_body = EditionAuthors,
    responses(
        (status = 200, description = "The Edition with its new Authors", body = Edition),
        (status = 404, description = "No such Edition, or not your own manual Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "More than 50 Authors, a blank or over-long Author name or an unknown Author id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set_authors(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
    Json(input): Json<EditionAuthors>,
) -> Result<Json<Edition>, ApiError> {
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    links::lock(&mut tx).await?;
    let done = sqlx::query!(
        "UPDATE editions SET updated_at = $3 WHERE id = $1 AND created_by = $2",
        id.get(),
        user.id.get(),
        now,
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    links::set_as_given(&mut tx, id, &input.authors, now).await?;
    let edition = stored(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(edition))
}
