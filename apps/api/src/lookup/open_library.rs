//! Open Library: `/isbn/{isbn}.json` for the edition, then its Work for the
//! authors, then up to three author documents in parallel (a failed author
//! fetch just leaves that author out). Each author is kept with their Open
//! Library id and, when their document has one, Wikidata id.
//!
//! The authors come from the Work because an edition record often lists
//! translators, unrelated people or duplicate author records (#81). The edition
//! record's authors are the fallback when the Work is missing, fails or names
//! nobody.

use futures_util::future::join_all;
use serde::Deserialize;
use tokio::sync::Semaphore;
use url::Url;

use super::{Answer, Candidate, MAX_AUTHORS, MAX_HOLD, first_year, held::Held, outbound::Outbound};
use crate::{
    authors::links::AuthorIdentity,
    clock::Clock,
    config::Config,
    editions::{CoverUrl, Format, Language, Source, Title, Year},
};

/// Books fetched at once. Each takes several calls, so letting every scan of a
/// burst start would leave them all half done at the deadline.
const MAX_BOOKS_IN_FLIGHT: usize = 4;

#[derive(Debug)]
pub(super) struct OpenLibrary {
    base: Url,
    http: Outbound,
    in_flight: Semaphore,
    clock: Clock,
    /// Documents already fetched, so the retry of a lookup that ran out of
    /// time only asks for what is missing.
    books: Held<EditionDoc>,
    work_authors: Held<Vec<KeyRef>>,
    people: Held<AuthorIdentity>,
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
}

/// A Work names its authors with a role: `[{ "author": { "key": … } }]`.
#[derive(Deserialize)]
struct WorkDoc {
    #[serde(default)]
    authors: Vec<WorkAuthor>,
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
    remote_ids: serde_json::Value,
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
            work_authors: Held::default(),
            people: Held::default(),
        }
    }

    pub(super) async fn find(&self, isbn13: &str) -> Answer<Candidate> {
        let _permit = self.in_flight.acquire().await;
        let doc = match self.book(isbn13).await {
            Answer::Known(doc) => doc,
            Answer::Unknown => return Answer::Unknown,
            Answer::Unavailable => return Answer::Unavailable,
        };
        let Some(title) = doc.title.as_deref().and_then(Title::truncated) else {
            return Answer::Unknown;
        };

        let work_keys = match doc.works.first().and_then(|w| work_path(&w.key)) {
            Some(path) => self.work_authors(path).await,
            None => Vec::new(),
        };
        let mut author_paths = usable_author_paths(&work_keys);
        if author_paths.is_empty() {
            author_paths = usable_author_paths(&doc.authors);
        }
        let fetches = author_paths.into_iter().map(|p| self.author(p));
        let authors = join_all(fetches).await.into_iter().flatten().collect();

        Answer::Known(Candidate {
            source: Source::OpenLibrary,
            title,
            authors,
            cover_url: doc
                .covers
                .iter()
                .flatten()
                .find(|id| **id > 0)
                .and_then(|id| {
                    CoverUrl::parse(&format!("https://covers.openlibrary.org/b/id/{id}-L.jpg"))
                }),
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
            format: Format::Physical,
        })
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

    /// The Work's author keys; empty when the Work fails or names nobody.
    async fn work_authors(&self, path: String) -> Vec<KeyRef> {
        if let Some(keys) = self.work_authors.get(&path, self.clock.now()) {
            return keys;
        }
        let Ok(url) = self.base.join(&path) else {
            return Vec::new();
        };
        let Answer::Known(work) = self.http.get_json::<WorkDoc>(url).await else {
            return Vec::new();
        };
        let keys: Vec<KeyRef> = work.authors.into_iter().map(|a| a.author).collect();
        let now = self.clock.now();
        self.work_authors.put(&path, keys.clone(), MAX_HOLD, now);
        keys
    }

    async fn author(&self, path: String) -> Option<AuthorIdentity> {
        if let Some(who) = self.people.get(&path, self.clock.now()) {
            return Some(who);
        }
        let url = self.base.join(&path).ok()?;
        let Answer::Known(author) = self.http.get_json::<AuthorDoc>(url).await else {
            return None;
        };
        let name = author.name.filter(|n| !n.trim().is_empty())?;
        let wikidata_id = author
            .remote_ids
            .get("wikidata")
            .and_then(|id| id.as_str())
            .filter(|id| is_wikidata_id(id));
        let ol_author_id = path.strip_prefix("authors/")?.strip_suffix(".json")?;
        let who = AuthorIdentity::from_open_library(&name, ol_author_id, wikidata_id);
        let now = self.clock.now();
        self.people.put(&path, who.clone(), MAX_HOLD, now);
        Some(who)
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
