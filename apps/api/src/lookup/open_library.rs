//! Open Library: `/isbn/{isbn}.json` for the edition, then up to three author
//! documents in parallel (a failed author fetch just leaves that author out).

use futures_util::future::join_all;
use serde::Deserialize;
use tokio::sync::Semaphore;
use url::Url;

use super::{Answer, Candidate, MAX_AUTHORS, MAX_HOLD, first_year, held::Held, outbound::Outbound};
use crate::{
    clock::Clock,
    config::Config,
    editions::{CoverUrl, Format, Language, Source, Year},
};

/// Books fetched at once. Each takes several calls, so letting every scan of a
/// burst start would leave them all half done at the deadline.
const MAX_BOOKS_IN_FLIGHT: usize = 4;

#[derive(Debug)]
pub struct OpenLibrary {
    base: Url,
    http: Outbound,
    in_flight: Semaphore,
    clock: Clock,
    /// Documents already fetched, so the retry of a lookup that ran out of
    /// time only asks for what is missing.
    books: Held<EditionDoc>,
    names: Held<String>,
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
}

#[derive(Deserialize)]
struct AuthorDoc {
    name: Option<String>,
}

impl OpenLibrary {
    pub fn new(config: &Config, clock: Clock) -> Self {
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
            names: Held::default(),
        }
    }

    pub async fn find(&self, isbn13: &str) -> Answer<Candidate> {
        let _permit = self.in_flight.acquire().await;
        let doc = match self.book(isbn13).await {
            Answer::Known(doc) => doc,
            Answer::Unknown => return Answer::Unknown,
            Answer::Unavailable => return Answer::Unavailable,
        };
        let Some(title) = doc
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Answer::Unknown;
        };

        let fetches = doc
            .authors
            .iter()
            .filter_map(|a| author_path(&a.key))
            .take(MAX_AUTHORS)
            .map(|p| self.author_name(p));
        let authors = join_all(fetches).await.into_iter().flatten().collect();

        Answer::Known(Candidate {
            source: Source::OpenLibrary,
            title: title.to_string(),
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

    async fn author_name(&self, path: String) -> Option<String> {
        if let Some(name) = self.names.get(&path, self.clock.now()) {
            return Some(name);
        }
        let url = self.base.join(&path).ok()?;
        let Answer::Known(author) = self.http.get_json::<AuthorDoc>(url).await else {
            return None;
        };
        let name = author.name?.trim().to_string();
        if name.is_empty() {
            return None;
        }
        let now = self.clock.now();
        self.names.put(&path, name.clone(), MAX_HOLD, now);
        Some(name)
    }
}

/// `/authors/OL34184A` becomes `authors/OL34184A.json`; anything else is
/// ignored so a provider cannot steer us to other paths.
fn author_path(key: &str) -> Option<String> {
    let id = key.strip_prefix("/authors/OL")?.strip_suffix('A')?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("authors/OL{id}A.json"))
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
}
