//! The BnF (French national library), asked for French ISBNs only: its SRU
//! search, answering UNIMARC records in `MarcXchange` XML, under the Licence
//! Ouverte (ADR 0016).
//!
//! The search also finds an ISBN quoted as erroneous, and one ISBN can have
//! several records, so only text records naming this very ISBN count, and one
//! of them is taken whole: fields of two records are never combined.
//!
//! Anything but an answer to the search, an SRU diagnostic or a 404 included,
//! is a failure and never "no record".

use std::time::Duration;

use roxmltree::{Document, Node};
use url::Url;

use super::{Answer, Candidate, MAX_AUTHORS, outbound::Outbound};
use crate::{
    authors::links::{AuthorIdentity, may_be_one_person},
    clock::Clock,
    config::Config,
    day::Day,
    editions::{Format, Language, PageCount, Source, Title, Year},
    isbn::Isbn13,
    series::seed::SeriesSeed,
    text::{Name, fold},
};

/// The namespace of an SRU answer.
const SRW: &str = "http://www.loc.gov/zing/srw/";
/// The namespace of the records in it.
const MARC: &str = "info:lc/xmlns/marcxchange-v2";

/// The fields naming people: main, other main and secondary contributors.
const PEOPLE: [&str; 3] = ["700", "701", "702"];

#[derive(Debug)]
pub(super) struct Bnf {
    base: Url,
    http: Outbound,
    clock: Clock,
}

impl Bnf {
    /// `timeout` is the most one call may take; the lookup cuts it off sooner.
    pub(super) fn new(config: &Config, clock: Clock, timeout: Duration) -> Self {
        let base = config.bnf_base_url.clone();
        Self {
            http: Outbound::new(
                &base,
                "shelf-api".to_string(),
                timeout,
                config.provider_min_interval,
            )
            .search(),
            base,
            clock,
        }
    }

    pub(super) async fn find(&self, isbn: &Isbn13) -> Answer<Book> {
        let mut url = self.base.clone();
        url.query_pairs_mut()
            .append_pair("version", "1.2")
            .append_pair("operation", "searchRetrieve")
            // Also finds the older records, catalogued under an ISBN-10.
            .append_pair("query", &format!("bib.fuzzyISBN adj \"{isbn}\""))
            .append_pair("recordSchema", "unimarcXchange")
            .append_pair("maximumRecords", "10");
        let body = match self.http.get_bytes(url).await {
            Answer::Known((body, _)) => body,
            Answer::Unknown => return Answer::Unknown,
            Answer::Unavailable => return Answer::Unavailable,
        };
        let text = std::str::from_utf8(&body).ok();
        let Some(document) = text.and_then(|text| Document::parse(text).ok()) else {
            tracing::warn!("BnF answer unreadable");
            return Answer::Unavailable;
        };
        let Some(records) = records(&document) else {
            tracing::warn!("BnF answered no search result");
            return Answer::Unavailable;
        };
        let best = records
            .into_iter()
            .filter(|r| r.is_text() && r.names(isbn))
            .filter_map(|r| Some((r.title()?, r)))
            .max_by_key(|(_, r)| r.rank(isbn));
        match best {
            Some((title, record)) => Answer::Known(self.book(title, record)),
            None => Answer::Unknown,
        }
    }

    fn book(&self, title: Title, record: Record<'_, '_>) -> Book {
        let people = record.people();
        let authors = people
            .iter()
            .filter(|(_, is_author)| *is_author)
            .take(MAX_AUTHORS)
            .map(|(name, _)| AuthorIdentity::named(name.clone()))
            .collect();
        let candidate = Candidate {
            source: Source::Bnf,
            title,
            authors,
            series: record.series().into_iter().collect(),
            cover_url: None,
            publication_year: record.year(),
            language: record.first("101", "a").and_then(|l| Language::parse(&l)),
            format: Format::Physical,
            page_count: record.first("215", "a").and_then(|d| page_count(&d)),
            bnf_retrieved_on: Some(Day(self.clock.today_in_paris())),
        };
        Book { candidate, people }
    }
}

/// The book as the BnF records it.
#[derive(Debug)]
pub(super) struct Book {
    candidate: Candidate,
    /// Everyone the record names, and whether they are among its Authors.
    people: Vec<(Name, bool)>,
}

impl Book {
    /// The book Open Library does not have.
    pub(super) fn alone(self) -> Candidate {
        self.candidate
    }

    /// The book both have: the BnF's record, which Open Library completes and
    /// gives its cover, its series and its Authors, less those the record names
    /// only as not being one. With none left, the record's stand, and with none
    /// there either, Open Library's all stay.
    /// The record's series stands where Open Library gives none, or none whose
    /// name it could read.
    pub(super) fn combined_with(self, open_library: Candidate) -> Candidate {
        let ours = self.candidate;
        let may_be_an_author = |author: &AuthorIdentity| {
            let mut listed = self
                .people
                .iter()
                .filter(|(name, _)| may_be_one_person(author.name(), name.as_str()))
                .peekable();
            listed.peek().is_none() || listed.any(|(_, is_author)| *is_author)
        };
        let mut authors = open_library.authors.clone();
        authors.retain(may_be_an_author);
        if authors.is_empty() {
            authors = ours.authors;
        }
        // Someone, rather than a book with no Author.
        if authors.is_empty() {
            authors = open_library.authors;
        }
        // Open Library's, so that French and English Editions share a Series.
        let none_usable = open_library.series.iter().all(|s| s.name_unread);
        let series = if none_usable && !ours.series.is_empty() {
            ours.series
        } else {
            open_library.series
        };
        Candidate {
            title: ours.title,
            authors,
            series,
            publication_year: ours.publication_year.or(open_library.publication_year),
            language: ours.language.or(open_library.language),
            page_count: ours.page_count.or(open_library.page_count),
            bnf_retrieved_on: ours.bnf_retrieved_on,
            ..open_library
        }
    }
}

/// The records of a search result; `None` when the document is not one: another
/// root, a diagnostic, or records it counts and does not give.
fn records<'a, 'input>(document: &'a Document<'input>) -> Option<Vec<Record<'a, 'input>>> {
    let root = document.root_element();
    if !root.has_tag_name((SRW, "searchRetrieveResponse"))
        || child(root, SRW, "diagnostics").is_some()
    {
        return None;
    }
    let count: u64 = child(root, SRW, "numberOfRecords")?.text()?.parse().ok()?;
    let records: Vec<Record> = child(root, SRW, "records")
        .into_iter()
        .flat_map(|r| r.children())
        .filter_map(|r| child(child(r, SRW, "recordData")?, MARC, "record"))
        .map(Record)
        .collect();
    (count == 0 || !records.is_empty()).then_some(records)
}

fn child<'a, 'input>(
    node: Node<'a, 'input>,
    namespace: &'static str,
    name: &'static str,
) -> Option<Node<'a, 'input>> {
    node.children().find(|n| n.has_tag_name((namespace, name)))
}

/// One UNIMARC record.
#[derive(Debug, Clone, Copy)]
struct Record<'a, 'input>(Node<'a, 'input>);

/// What a contributor did for the book, as far as Authors go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Writer,
    Illustrator,
    Other,
}

impl Role {
    /// A UNIMARC relator code: author and scenarist write.
    fn of_code(code: &str) -> Self {
        match code {
            "070" | "690" => Self::Writer,
            "440" => Self::Illustrator,
            _ => Self::Other,
        }
    }

    /// The words recent records give instead of a code. The same subfield
    /// also holds mere descriptions of the person ("romancière").
    fn of_label(label: &str) -> Option<Self> {
        match fold(label).as_str() {
            "auteur du texte" | "autrice du texte" => Some(Self::Writer),
            "illustrateur" | "illustratrice" => Some(Self::Illustrator),
            "traducteur"
            | "traductrice"
            | "photographe"
            | "coloriste"
            | "couleurs"
            | "mise en couleurs"
            | "preface"
            | "prefacier"
            | "prefaciere"
            | "auteur de la preface"
            | "autrice de la preface"
            | "postface"
            | "postfacier"
            | "postfaciere"
            | "auteur de la postface"
            | "autrice de la postface" => Some(Self::Other),
            _ => None,
        }
    }
}

impl<'a, 'input> Record<'a, 'input> {
    fn fields(self, tag: &'static str) -> impl Iterator<Item = Field<'a, 'input>> {
        self.0
            .children()
            .filter(move |n| n.has_tag_name((MARC, "datafield")) && n.attribute("tag") == Some(tag))
            .map(Field)
    }

    /// The first such subfield of any field with this tag.
    fn first(self, tag: &'static str, code: &'static str) -> Option<String> {
        self.fields(tag).find_map(|f| f.first(code))
    }

    /// Text, as opposed to a recording or a film: the leader's seventh
    /// character.
    fn is_text(self) -> bool {
        let leader = child(self.0, MARC, "leader").and_then(|l| l.text());
        leader.and_then(|l| l.chars().nth(6)) == Some('a')
    }

    /// Whether this is the book's own ISBN, as ISBN (010) or barcode (073),
    /// not one quoted as erroneous (010$z).
    fn names(self, isbn: &Isbn13) -> bool {
        ["010", "073"]
            .into_iter()
            .flat_map(|tag| self.fields(tag).flat_map(|f| f.all("a")))
            .any(|given| Isbn13::parse(&given).as_ref() == Some(isbn))
    }

    /// Which of several records of an ISBN to take, the greatest first: one
    /// that prints this ISBN-13 (the barcode of an old ISBN-10 record can
    /// carry a reused one), a full one over a stub without role codes, one
    /// linked to a series, then the newest. The ARK only settles ties, so
    /// that the order of the answer never decides.
    fn rank(self, isbn: &Isbn13) -> (bool, bool, bool, Option<i32>, &'a str) {
        let printed = self
            .fields("010")
            .flat_map(|f| f.all("a"))
            .any(|given| given.replace(['-', ' '], "") == isbn.as_str());
        let coded = PEOPLE.into_iter().any(|tag| self.first(tag, "4").is_some());
        (
            printed,
            coded,
            self.series().is_some(),
            self.year().map(Year::get),
            self.0.attribute("id").unwrap_or_default(),
        )
    }

    /// The year of publication, from the coded data.
    fn year(self) -> Option<Year> {
        let coded = self.first("100", "a")?;
        coded.get(9..13)?.parse().ok().and_then(Year::new)
    }

    /// The series the record links to (461) and its number there. The
    /// collection (225 and 410) is often a publisher's and is never read, nor
    /// is a technical grouping, titled in brackets.
    fn series(self) -> Option<SeriesSeed> {
        self.fields("461").find_map(|field| {
            // A second title is the volume's or the writer's.
            let title = field.first("t")?;
            let title = match title.strip_suffix('.') {
                Some(cut) if !cut.ends_with('.') => cut,
                _ => &title,
            };
            if title.starts_with('[') {
                return None;
            }
            let name = Name::provided(title)?;
            Some(SeriesSeed::named(name, field.first("v").as_deref()))
        })
    }

    /// The title, with the volume when there is one: a volume's main title is
    /// often only its series' name.
    fn title(self) -> Option<Title> {
        let field = self.fields("200").next()?;
        let mut title = field.first("a")?;
        if let Some(number) = field.first("h") {
            title = format!("{title}, {number}");
        }
        if let Some(name) = field.first("i") {
            title = format!("{title} : {name}");
        }
        Title::truncated(&title)
    }

    /// Everyone named, in the record's order, and whether they are an Author:
    /// the writers are, or the illustrators of a book with none. A person is
    /// one however often they are listed, and one whose role is not said
    /// counts as a writer.
    fn people(self) -> Vec<(Name, bool)> {
        let mut people: Vec<(String, Name, Vec<Role>)> = Vec::new();
        for field in PEOPLE.into_iter().flat_map(|tag| self.fields(tag)) {
            let Some(surname) = field.first("a") else {
                continue;
            };
            let full = match field.first("b") {
                Some(forename) => format!("{forename} {surname}"),
                None => surname,
            };
            let Some(name) = Name::provided(&full) else {
                continue;
            };
            // The BnF's id of the person, else their name.
            let person = field
                .first("3")
                .unwrap_or_else(|| name.as_str().to_string());
            let mut roles: Vec<Role> = field.all("4").map(|c| Role::of_code(&c)).collect();
            if roles.is_empty() {
                roles.extend(field.all("c").filter_map(|c| Role::of_label(&c)));
            }
            match people.iter_mut().find(|(known, ..)| *known == person) {
                Some((.., known)) => known.append(&mut roles),
                None => people.push((person, name, roles)),
            }
        }
        for (.., roles) in &mut people {
            if roles.is_empty() {
                roles.push(Role::Writer);
            }
        }
        let wanted = if people.iter().any(|(.., r)| r.contains(&Role::Writer)) {
            Role::Writer
        } else {
            Role::Illustrator
        };
        people
            .into_iter()
            .map(|(_, name, roles)| (name, roles.contains(&wanted)))
            .collect()
    }
}

/// One data field of a record.
#[derive(Debug, Clone, Copy)]
struct Field<'a, 'input>(Node<'a, 'input>);

impl<'a, 'input> Field<'a, 'input> {
    /// Every non-blank subfield with this code, cleaned.
    fn all(self, code: &'static str) -> impl Iterator<Item = String> + use<'a, 'input> {
        self.0
            .children()
            .filter(move |n| {
                n.has_tag_name((MARC, "subfield")) && n.attribute("code") == Some(code)
            })
            .filter_map(|n| n.text())
            .map(clean)
            .filter(|text| !text.is_empty())
    }

    fn first(self, code: &'static str) -> Option<String> {
        self.all(code).next()
    }
}

/// Without the control characters that mark what sorting skips ("Une " in
/// "Une aventure"), keeping the text between them.
fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !('\u{80}'..='\u{9f}').contains(c))
        .collect();
    kept.trim().to_string()
}

/// The pages of a physical description such as "1 vol. (515 p.-[18] p. de
/// pl.)": the first number counting pages other than plates. `None` for a set
/// of several volumes, whose pages are not one book's.
fn page_count(description: &str) -> Option<PageCount> {
    let text = description.trim().to_lowercase();
    let after_volumes = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let volumes: u32 = text[..text.len() - after_volumes.len()]
        .parse()
        .unwrap_or(0);
    if text.starts_with("coffret") || volumes > 1 && after_volumes.trim_start().starts_with("vol") {
        return None;
    }
    let mut rest = text.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let from = &rest[start..];
        rest = from.trim_start_matches(|c: char| c.is_ascii_digit());
        if counts_pages(rest) {
            let number: i64 = from[..from.len() - rest.len()].parse().ok()?;
            return PageCount::provided(&number.into());
        }
    }
    None
}

/// Whether what follows a number says it counts pages: "p" or "pages", maybe
/// after a closing bracket and unnumbered pages ("-[8]").
fn counts_pages(after: &str) -> bool {
    let mut after = after.strip_prefix(']').unwrap_or(after);
    let unnumbered = after
        .trim_start()
        .strip_prefix('-')
        .and_then(|s| s.trim_start().strip_prefix('['))
        .and_then(|s| {
            let rest = s.trim_start_matches(|c: char| c.is_ascii_digit());
            (rest.len() < s.len()).then_some(rest)?.strip_prefix(']')
        });
    if let Some(rest) = unnumbered {
        after = rest;
    }
    let word = after.trim_start();
    let Some(rest) = ["pages", "p"].iter().find_map(|unit| {
        word.strip_prefix(unit)
            .filter(|rest| !rest.starts_with(char::is_alphanumeric))
    }) else {
        return false;
    };
    // "16 p. de pl." counts plates; in "320-[16] p. de pl." they are the
    // unnumbered ones.
    let plates = rest.trim_start_matches(['.', ' ']).starts_with("de pl");
    unnumbered.is_some() || !plates
}
