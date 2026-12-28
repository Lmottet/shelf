//! Google Books: `GET volumes?q=isbn:{isbn}&key=...`. Hits are never saved by
//! lookup, only held until the User confirms.

use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use super::{Answer, Candidate, MAX_AUTHORS, first_year, outbound::Outbound};
use crate::{
    authors::links::AuthorIdentity,
    config::Config,
    editions::{CoverUrl, Format, Language, PageCount, Source, Title, Year},
    text::Name,
};

#[derive(Debug)]
pub(super) struct GoogleBooks {
    base: Url,
    key: SecretString,
    http: Outbound,
}

#[derive(Deserialize)]
struct Volumes {
    #[serde(default)]
    items: Vec<Volume>,
}

#[derive(Deserialize)]
struct Volume {
    #[serde(rename = "volumeInfo")]
    info: Option<VolumeInfo>,
}

#[derive(Deserialize)]
struct VolumeInfo {
    title: Option<String>,
    #[serde(default)]
    authors: Vec<String>,
    #[serde(rename = "publishedDate")]
    published_date: Option<String>,
    language: Option<String>,
    #[serde(rename = "industryIdentifiers", default)]
    identifiers: Vec<Identifier>,
    #[serde(rename = "imageLinks")]
    image_links: Option<ImageLinks>,
    /// Read loosely: an odd value must not cost the book.
    #[serde(rename = "pageCount", default)]
    page_count: Value,
}

#[derive(Deserialize)]
struct Identifier {
    #[serde(rename = "type")]
    kind: String,
    identifier: String,
}

#[derive(Deserialize)]
struct ImageLinks {
    thumbnail: Option<String>,
    #[serde(rename = "smallThumbnail")]
    small_thumbnail: Option<String>,
}

impl GoogleBooks {
    pub(super) fn new(config: &Config) -> Self {
        let base = config.google_books_base_url.clone();
        Self {
            http: Outbound::new(
                &base,
                "shelf-api".to_string(),
                config.provider_timeout,
                config.provider_min_interval,
            ),
            key: config.google_books_api_key.clone(),
            base,
        }
    }

    /// A hit carries how long Google lets it be held (zero when the response
    /// had no usable `Cache-Control: max-age`).
    pub(super) async fn find(&self, isbn13: &str) -> Answer<(Candidate, Duration)> {
        let Ok(mut url) = self.base.join("volumes") else {
            return Answer::Unavailable;
        };
        url.query_pairs_mut()
            .append_pair("q", &format!("isbn:{isbn13}"))
            .append_pair("maxResults", "5")
            .append_pair("key", self.key.expose_secret());
        match self.http.get_json_cached::<Volumes>(url).await {
            Answer::Known((volumes, max_age)) => {
                let found = volumes
                    .items
                    .into_iter()
                    .filter_map(|v| v.info)
                    .find_map(|info| candidate(isbn13, info));
                match found {
                    Some(c) => Answer::Known((c, max_age.unwrap_or(Duration::ZERO))),
                    None => Answer::Unknown,
                }
            }
            Answer::Unknown => Answer::Unknown,
            Answer::Unavailable => Answer::Unavailable,
        }
    }
}

/// Only a volume that lists this very ISBN-13 counts: the `isbn:` query can
/// return loosely related volumes.
fn candidate(isbn13: &str, info: VolumeInfo) -> Option<Candidate> {
    if !info
        .identifiers
        .iter()
        .any(|i| i.kind == "ISBN_13" && i.identifier == isbn13)
    {
        return None;
    }
    let title = info.title.as_deref().and_then(Title::truncated)?;
    Some(Candidate {
        source: Source::Google,
        title,
        series: Vec::new(),
        authors: info
            .authors
            .iter()
            .filter_map(|a| Name::provided(a))
            .take(MAX_AUTHORS)
            .map(AuthorIdentity::named)
            .collect(),
        cover_url: info
            .image_links
            .and_then(|l| l.thumbnail.or(l.small_thumbnail))
            .and_then(|u| https_cover(&u))
            .and_then(|u| CoverUrl::parse(&u)),
        publication_year: info
            .published_date
            .as_deref()
            .and_then(first_year)
            .and_then(Year::new),
        language: info
            .language
            .as_deref()
            .and_then(iso639_2b)
            .and_then(|l| Language::parse(&l)),
        format: Format::Physical,
        page_count: PageCount::provided(&info.page_count),
        bnf_retrieved_on: None,
    })
}

/// Google serves thumbnails over http; upgrade to https, and accept only
/// Google's own hosts so a response cannot point covers anywhere else.
fn https_cover(raw: &str) -> Option<String> {
    let mut url = Url::parse(raw).ok()?;
    let host = url.host_str()?;
    if !(host == "books.google.com" || host.ends_with(".googleusercontent.com")) {
        return None;
    }
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.set_scheme("https").ok()?;
    Some(url.into())
}

/// Google reports two-letter codes; Editions keep ISO 639-2/B ones. Unknown
/// codes leave the language empty rather than guessing.
fn iso639_2b(code: &str) -> Option<String> {
    let three = match code.to_ascii_lowercase().split('-').next()? {
        "en" => "eng",
        "fr" => "fre",
        "de" => "ger",
        "es" => "spa",
        "it" => "ita",
        "nl" => "dut",
        "pt" => "por",
        "ru" => "rus",
        "ja" => "jpn",
        "zh" => "chi",
        "ar" => "ara",
        "pl" => "pol",
        "sv" => "swe",
        "da" => "dan",
        "no" | "nb" => "nor",
        "fi" => "fin",
        "el" => "gre",
        "cs" => "cze",
        "tr" => "tur",
        "ko" => "kor",
        "la" => "lat",
        _ => return None,
    };
    Some(three.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_upgraded_to_https_and_limited_to_google_hosts() {
        assert_eq!(
            https_cover("http://books.google.com/books/content?id=x&zoom=1").as_deref(),
            Some("https://books.google.com/books/content?id=x&zoom=1")
        );
        assert_eq!(https_cover("http://evil.example/a.jpg"), None);
        assert_eq!(https_cover("javascript:alert(1)"), None);
        assert_eq!(https_cover(""), None);
    }

    #[test]
    fn two_letter_languages_become_three_letter() {
        for (two, three) in [
            ("en", "eng"),
            ("fr", "fre"),
            ("de", "ger"),
            ("es", "spa"),
            ("it", "ita"),
            ("nl", "dut"),
            ("pt", "por"),
            ("ru", "rus"),
            ("ja", "jpn"),
            ("zh", "chi"),
            ("ar", "ara"),
            ("pl", "pol"),
            ("sv", "swe"),
            ("da", "dan"),
            ("no", "nor"),
            ("nb", "nor"),
            ("fi", "fin"),
            ("el", "gre"),
            ("cs", "cze"),
            ("tr", "tur"),
            ("ko", "kor"),
            ("la", "lat"),
            ("FR-ca", "fre"),
        ] {
            assert_eq!(iso639_2b(two).as_deref(), Some(three), "{two}");
        }
        assert_eq!(iso639_2b("xx"), None);
    }
}
