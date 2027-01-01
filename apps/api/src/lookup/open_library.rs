//! Open Library: `/isbn/{isbn}.json` for the edition, then its Work for the
//! authors, then up to three author documents in parallel (a failed author
//! fetch just leaves that author out). Each author is kept with their Open
//! Library id and, when their document has one, Wikidata id.
//!
//! The authors come from the Work because an edition record often lists
//! translators, unrelated people or duplicate author records (#81). The edition
//! record's authors are the fallback when the Work is missing, fails or names
//! nobody.
//!
//! The Work also names the series the book is in. A series' document is only
//! asked for its name, when Shelf has no Series under its key, and only until
//! the series deadline: a book is worth more than knowing its series.

use crate::error::log_failure;
use futures_util::future::{join, join_all};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use tokio::{
    sync::Semaphore,
    time::{Instant, timeout_at},
};
use url::Url;

use super::{
    Answer, Candidate, MAX_AUTHORS, MAX_HOLD, covers::Covered, first_year, held::Held,
    outbound::Outbound,
};
use crate::{
    authors::links::AuthorIdentity,
    clock::Clock,
    config::Config,
    editions::{CoverUrl, Format, Language, PageCount, Source, Title, Year},
    series::seed::{self, SeriesSeed},
    text::Name,
};

/// Books fetched at once. Each takes several calls, so letting every scan of a
/// burst start would leave them all half done at the deadline.
const MAX_BOOKS_IN_FLIGHT: usize = 4;

/// Most series followed for one book; a real one is in one or two.
const MAX_SERIES: usize = 3;

#[derive(Debug)]
pub(super) struct OpenLibrary {
    base: Url,
    http: Outbound,
    in_flight: Semaphore,
    clock: Clock,
    /// Documents already fetched, so the retry of a lookup that ran out of
    /// time only asks for what is missing.
    books: Held<EditionDoc>,
    works: Held<Work>,
    people: Held<AuthorIdentity>,
    series_names: Held<Name>,
}

/// What is read from a Work.
#[derive(Debug, Clone, Default)]
struct Work {
    authors: Vec<KeyRef>,
    series: Vec<SeriesEntry>,
}

#[derive(Debug, Clone)]
struct SeriesEntry {
    key: String,
    position: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct KeyRef {
    #[serde(default)]
    key: String,
}

#[derive(Debug, Clone, Deserialize)]
struct EditionDoc {
    title: Option<String>,
    #[serde(default)]
    authors: Vec<KeyRef>,
    publish_date: Option<String>,
    #[serde(default)]
    languages: Vec<KeyRef>,
    #[serde(default)]
    covers: Vec<Option<i64>>,
    #[serde(default)]
    works: Vec<KeyRef>,
    /// Of this edition. Read loosely: an odd value must not cost the book.
    #[serde(default)]
    number_of_pages: Value,
    /// Free text, such as `Hardcover` or `eAudiobook`.
    #[serde(default)]
    physical_format: Value,
}

/// A Work names its authors with a role: `[{ "author": { "key": … } }]`.
#[derive(Deserialize)]
struct WorkDoc {
    #[serde(default)]
    authors: Vec<WorkAuthor>,
    /// `[{ "series": { "key": … }, "position": "…" }]`. Read loosely: an odd
    /// value must not cost the authors.
    #[serde(default)]
    series: Value,
}

/// `/search.json`, one entry per book.
#[derive(Deserialize)]
struct SearchDoc {
    #[serde(default)]
    docs: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    title: Option<String>,
    #[serde(default)]
    author_name: Vec<String>,
    cover_i: Option<i64>,
}

/// The books of a search asked for at most.
const SEARCHED: &str = "10";

#[derive(Deserialize)]
struct SeriesDoc {
    name: Option<String>,
}

#[derive(Deserialize)]
struct WorkAuthor {
    author: KeyRef,
}

#[derive(Deserialize)]
struct AuthorDoc {
    name: Option<String>,
    /// Free-form, so read loosely: an odd value must not cost the author.
    #[serde(default)]
    remote_ids: Value,
}

impl OpenLibrary {
    pub(super) fn new(config: &Config, clock: Clock) -> Self {
        let base = config.open_library_base_url.clone();
        let user_agent = format!("shelf-api ({})", config.open_library_contact_email);
        Self {
            http: Outbound::new(
                &base,
                user_agent,
                config.provider_timeout,
                config.provider_min_interval,
            ),
            base,
            in_flight: Semaphore::new(MAX_BOOKS_IN_FLIGHT),
            clock,
            books: Held::default(),
            works: Held::default(),
            people: Held::default(),
            series_names: Held::default(),
        }
    }

    /// The book, with what can be had of its series by `series_by`. `db` tells
    /// which series Shelf already has.
    pub(super) async fn find(
        &self,
        isbn13: &str,
        series_by: Instant,
        db: &PgPool,
    ) -> Answer<Candidate> {
        let _permit = self.in_flight.acquire().await;
        let doc = match self.book(isbn13).await {
            Answer::Known(doc) => doc,
            Answer::Unknown => return Answer::Unknown,
            Answer::Unavailable => return Answer::Unavailable,
        };
        let Some(title) = doc.title.as_deref().and_then(Title::truncated) else {
            return Answer::Unknown;
        };

        let work = match doc.works.first().and_then(|w| work_path(&w.key)) {
            Some(path) => self.work(path).await,
            None => Work::default(),
        };
        let mut author_paths = usable_author_paths(&work.authors);
        if author_paths.is_empty() {
            author_paths = usable_author_paths(&doc.authors);
        }
        let fetches = author_paths.into_iter().map(|p| self.author(p));
        // Authors first, so theirs are the next call slots.
        let (authors, series) =
            join(join_all(fetches), self.series(&work.series, series_by, db)).await;
        let authors = authors.into_iter().flatten().collect();

        Answer::Known(Candidate {
            source: Source::OpenLibrary,
            title,
            authors,
            series,
            cover_url: doc.covers.iter().flatten().find_map(|id| cover(*id)),
            publication_year: doc
                .publish_date
                .as_deref()
                .and_then(first_year)
                .and_then(Year::new),
            language: doc
                .languages
                .iter()
                .find_map(|l| l.key.strip_prefix("/languages/"))
                .and_then(Language::parse),
            format: format(&doc.physical_format),
            page_count: PageCount::provided(&doc.number_of_pages),
            bnf_retrieved_on: None,
        })
    }

    /// The books of that title and Author that have a cover.
    pub(super) async fn search(&self, title: &str, author: &str) -> Answer<Vec<Covered>> {
        let Ok(mut url) = self.base.join("search.json") else {
            return Answer::Unavailable;
        };
        url.query_pairs_mut()
            .append_pair("title", title)
            .append_pair("author", author)
            .append_pair("fields", "title,author_name,cover_i")
            .append_pair("limit", SEARCHED);
        match self.http.get_json::<SearchDoc>(url).await {
            Answer::Known(found) => Answer::Known(
                found
                    .docs
                    .into_iter()
                    .filter_map(|hit| {
                        Some(Covered {
                            title: hit.title?,
                            authors: hit.author_name,
                            cover: cover(hit.cover_i?)?,
                        })
                    })
                    .collect(),
            ),
            Answer::Unknown => Answer::Unknown,
            Answer::Unavailable => Answer::Unavailable,
        }
    }

    async fn book(&self, isbn13: &str) -> Answer<EditionDoc> {
        if let Some(doc) = self.books.get(isbn13, self.clock.now()) {
            return Answer::Known(doc);
        }
        let Ok(url) = self.base.join(&format!("isbn/{isbn13}.json")) else {
            return Answer::Unavailable;
        };
        let answer = self.http.get_json::<EditionDoc>(url).await;
        if let Answer::Known(doc) = &answer {
            let now = self.clock.now();
            self.books.put(isbn13, doc.clone(), MAX_HOLD, now);
        }
        answer
    }

    /// The Work's author keys and series; empty when the Work fails.
    async fn work(&self, path: String) -> Work {
        if let Some(work) = self.works.get(&path, self.clock.now()) {
            return work;
        }
        let Ok(url) = self.base.join(&path) else {
            return Work::default();
        };
        let Answer::Known(doc) = self.http.get_json::<WorkDoc>(url).await else {
            return Work::default();
        };
        let work = Work {
            authors: doc.authors.into_iter().map(|a| a.author).collect(),
            series: series_entries(&doc.series),
        };
        let now = self.clock.now();
        self.works.put(&path, work.clone(), MAX_HOLD, now);
        work
    }

    /// A seed per series, named if Shelf needs the name and it came in time.
    async fn series(&self, entries: &[SeriesEntry], by: Instant, db: &PgPool) -> Vec<SeriesSeed> {
        let seeds = usable_seeds(entries);
        if seeds.is_empty() {
            return seeds;
        }
        let keys: Vec<String> = seeds.iter().filter_map(|s| s.ol_key.clone()).collect();
        // Not knowing only costs a call: seeds are matched by key on save.
        let unknown = seed::unknown_keys(db, &keys).await.unwrap_or_else(|e| {
            log_failure!(&e, "known series unreadable");
            keys
        });
        let named = seeds.into_iter().map(|mut seed| {
            let key = seed.ol_key.clone().filter(|key| unknown.contains(key));
            async move {
                if let Some(key) = key {
                    let name = self.series_name(&key);
                    seed.name = timeout_at(by, name).await.unwrap_or_else(|_| {
                        tracing::warn!("series name not read in time");
                        None
                    });
                    seed.name_unread = seed.name.is_none();
                }
                seed
            }
        });
        join_all(named).await
    }

    async fn series_name(&self, ol_key: &str) -> Option<Name> {
        if let Some(name) = self.series_names.get(ol_key, self.clock.now()) {
            return Some(name);
        }
        let url = self.base.join(&format!("series/{ol_key}.json")).ok()?;
        let Answer::Known(doc) = self.http.get_json::<SeriesDoc>(url).await else {
            return None;
        };
        let name = Name::provided(&doc.name?)?;
        let now = self.clock.now();
        self.series_names.put(ol_key, name.clone(), MAX_HOLD, now);
        Some(name)
    }

    async fn author(&self, path: String) -> Option<AuthorIdentity> {
        if let Some(who) = self.people.get(&path, self.clock.now()) {
            return Some(who);
        }
        let url = self.base.join(&path).ok()?;
        let Answer::Known(author) = self.http.get_json::<AuthorDoc>(url).await else {
            return None;
        };
        let name = Name::provided(&author.name?)?;
        let wikidata_id = author
            .remote_ids
            .get("wikidata")
            .and_then(|id| id.as_str())
            .filter(|id| is_wikidata_id(id));
        let ol_author_id = path.strip_prefix("authors/")?.strip_suffix(".json")?;
        let who = AuthorIdentity::from_open_library(name, ol_author_id, wikidata_id);
        let now = self.clock.now();
        self.people.put(&path, who.clone(), MAX_HOLD, now);
        Some(who)
    }
}

/// The large cover of that number; Open Library writes -1 for none.
fn cover(id: i64) -> Option<CoverUrl> {
    (id > 0)
        .then(|| format!("https://covers.openlibrary.org/b/id/{id}-L.jpg"))
        .and_then(|url| CoverUrl::parse(&url))
}

/// Audio when the edition says so, unless it is a paper book sold with a disc.
fn format(physical_format: &Value) -> Format {
    let given = physical_format.as_str().unwrap_or_default().to_lowercase();
    let says = |words: [&str; 2]| words.iter().any(|word| given.contains(word));
    if says(["audio", "mp3"]) && !says(["paperback", "hardcover"]) {
        Format::Audio
    } else {
        Format::Physical
    }
}

/// `Q<digits>`, Wikidata's item id.
fn is_wikidata_id(id: &str) -> bool {
    id.strip_prefix('Q')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The first [`MAX_AUTHORS`] keys that are plain author keys, as paths.
fn usable_author_paths(keys: &[KeyRef]) -> Vec<String> {
    keys.iter()
        .filter_map(|a| author_path(&a.key))
        .take(MAX_AUTHORS)
        .collect()
}

/// The entries of a Work's `series` that have a key.
fn series_entries(series: &Value) -> Vec<SeriesEntry> {
    let entries = series.as_array().map_or_default(Vec::as_slice);
    entries
        .iter()
        .filter_map(|entry| {
            Some(SeriesEntry {
                key: entry["series"]["key"].as_str()?.to_string(),
                position: entry["position"].as_str().map(str::to_string),
            })
        })
        .collect()
}

/// Seeds for the first [`MAX_SERIES`] entries with a plain series key, one per
/// series.
fn usable_seeds(entries: &[SeriesEntry]) -> Vec<SeriesSeed> {
    let mut seeds: Vec<SeriesSeed> = Vec::new();
    for entry in entries {
        let Some(ol_key) = series_id(&entry.key) else {
            continue;
        };
        if seeds.len() == MAX_SERIES || seeds.iter().any(|s| s.ol_key.as_deref() == Some(ol_key)) {
            continue;
        }
        seeds.push(SeriesSeed::keyed(ol_key, entry.position.as_deref()));
    }
    seeds
}

/// `/series/OL327003L` becomes `OL327003L`.
fn series_id(key: &str) -> Option<&str> {
    record_path(key, "series", 'L')?;
    key.strip_prefix("/series/")
}

/// `/authors/OL34184A` becomes `authors/OL34184A.json`.
fn author_path(key: &str) -> Option<String> {
    record_path(key, "authors", 'A')
}

/// `/works/OL45804W` becomes `works/OL45804W.json`.
fn work_path(key: &str) -> Option<String> {
    record_path(key, "works", 'W')
}

/// `/{kind}/OL<digits>{suffix}` becomes `{kind}/OL<digits>{suffix}.json`;
/// anything else is ignored so a provider cannot steer us to other paths.
fn record_path(key: &str, kind: &str, suffix: char) -> Option<String> {
    let id = key
        .strip_prefix('/')?
        .strip_prefix(kind)?
        .strip_prefix("/OL")?
        .strip_suffix(suffix)?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{kind}/OL{id}{suffix}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_author_keys_are_fetched() {
        assert_eq!(
            author_path("/authors/OL34184A").as_deref(),
            Some("authors/OL34184A.json")
        );
        for bad in [
            "/authors/OL1A/../x",
            "/works/OL1W",
            "//evil/OL1A",
            "",
            "/authors/OLA",
        ] {
            assert_eq!(author_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_plain_series_keys_are_followed() {
        assert_eq!(series_id("/series/OL327003L"), Some("OL327003L"));
        for bad in [
            "/series/OL1L/../x",
            "/works/OL1W",
            "//evil/OL1L",
            "",
            "/series/OLL",
            "/series/OL1L.json",
        ] {
            assert_eq!(series_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_work_seeds_each_of_its_series_once_and_only_a_few() {
        let series = serde_json::json!([
            { "series": { "key": "/series/OL1L" }, "position": "1" },
            { "series": { "key": "/series/OL1L" }, "position": "2" },
            { "series": "odd" },
            null,
            { "series": { "key": "/series/OL2L" }, "position": 7 },
            { "series": { "key": "/series/OL3L" } },
            { "series": { "key": "/series/OL4L" } },
        ]);
        let seeds = usable_seeds(&series_entries(&series));
        assert_eq!(
            seeds,
            [("OL1L", Some("1")), ("OL2L", None), ("OL3L", None)]
                .map(|(key, position)| SeriesSeed::keyed(key, position))
        );
        assert_eq!(series_entries(&serde_json::json!("odd")).len(), 0);
    }

    #[test]
    fn only_plain_work_keys_are_fetched() {
        assert_eq!(
            work_path("/works/OL17352669W").as_deref(),
            Some("works/OL17352669W.json")
        );
        for bad in [
            "/works/OL1W/../x",
            "/authors/OL1A",
            "//evil/OL1W",
            "",
            "/works/OLW",
            "/works/OL1W.json",
        ] {
            assert_eq!(work_path(bad), None, "{bad}");
        }
    }
}
