//! Open Library: `/isbn/{isbn}.json` for the edition, then up to three author
//! documents in parallel (a failed author fetch just leaves that author out).

use futures_util::future::join_all;
use serde::Deserialize;
use tokio::sync::Semaphore;
use url::Url;

use super::{
    Candidate, Outcome,
    outbound::{Fetched, Outbound},
};
use crate::{
    config::Config,
    editions::{Format, Source},
};

const MAX_AUTHORS: usize = 3;
/// Books fetched at once. Each takes several calls, so letting every scan of a
/// burst start would leave them all half done at the deadline.
const MAX_BOOKS_IN_FLIGHT: usize = 4;

#[derive(Debug)]
pub struct OpenLibrary {
    base: Url,
    http: Outbound,
    in_flight: Semaphore,
}

#[derive(Deserialize)]
struct KeyRef {
    #[serde(default)]
    key: String,
}

#[derive(Deserialize)]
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
    pub fn new(config: &Config) -> Self {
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
        }
    }

    pub async fn find(&self, isbn13: &str) -> Outcome {
        let _permit = self.in_flight.acquire().await;
        let Ok(url) = self.base.join(&format!("isbn/{isbn13}.json")) else {
            return Outcome::Unavailable;
        };
        let doc = match self.http.get_json::<EditionDoc>(url).await {
            Fetched::Body(doc) => doc,
            Fetched::NotFound => return Outcome::NotFound,
            Fetched::Failed => return Outcome::Unavailable,
        };
        let Some(title) = doc
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Outcome::NotFound;
        };

        let fetches = doc
            .authors
            .iter()
            .filter_map(|a| author_path(&a.key))
            .take(MAX_AUTHORS)
            .map(|p| self.author_name(p));
        let authors = join_all(fetches).await.into_iter().flatten().collect();

        Outcome::Found(Candidate {
            source: Source::OpenLibrary,
            title: title.to_string(),
            authors,
            cover_url: doc
                .covers
                .iter()
                .flatten()
                .find(|id| **id > 0)
                .map(|id| format!("https://covers.openlibrary.org/b/id/{id}-L.jpg")),
            publication_year: doc.publish_date.as_deref().and_then(first_year),
            language: doc
                .languages
                .iter()
                .find_map(|l| l.key.strip_prefix("/languages/"))
                .filter(|l| l.len() == 3 && l.bytes().all(|b| b.is_ascii_lowercase()))
                .map(str::to_string),
            format: Format::Physical,
        })
    }

    async fn author_name(&self, path: String) -> Option<String> {
        let url = self.base.join(&path).ok()?;
        match self.http.get_json::<AuthorDoc>(url).await {
            Fetched::Body(a) => a
                .name
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty()),
            _ => None,
        }
    }
}

/// `/authors/OL34184A` becomes `authors/OL34184A.json`; anything else is
/// ignored so a provider cannot steer us to other paths.
fn author_path(key: &str) -> Option<String> {
    let id = key.strip_prefix("/authors/OL")?.strip_suffix('A')?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("authors/OL{id}A.json"))
}

/// The first run of exactly four digits, as a year.
fn first_year(s: &str) -> Option<i32> {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|run| run.len() == 4)
        .and_then(|run| run.parse().ok())
        .filter(|y| (1..=9999).contains(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_is_the_first_four_digit_run() {
        assert_eq!(first_year("October 1, 1988"), Some(1988));
        assert_eq!(first_year("20 Luglio 2026"), Some(2026));
        assert_eq!(first_year("1999-05-01"), Some(1999));
        assert_eq!(first_year("c1850"), Some(1850));
        assert_eq!(first_year("12345"), None);
        assert_eq!(first_year("May"), None);
        assert_eq!(first_year("0000"), None);
    }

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
