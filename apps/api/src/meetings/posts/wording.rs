//! What a Meeting post says, in French, following "Words on screen" in
//! `PRODUCT.md`. The place and the description are as the Admin wrote them.

use std::borrow::Cow;

use super::{Claimed, Kind};
use crate::meetings::notifications::french_when;

/// The most Discord takes. Counted in UTF-16, which is never less than it
/// counts.
const MAX_LENGTH: usize = 2_000;

/// What a title is cut to when the post does not fit with them whole.
const SHORT_TITLE: usize = 100;

const ANSWER: &str = "Dis dans l’appli si tu viens.";

fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text`, ending in "…" if it is longer than `max`.
fn cut(text: &str, max: usize) -> Cow<'_, str> {
    if length(text) <= max {
        return text.into();
    }
    let mut room = max.saturating_sub(length("…"));
    let mut kept: String = text
        .chars()
        .take_while(|c| {
            let left = room.checked_sub(c.len_utf16());
            room = left.unwrap_or(0);
            left.is_some()
        })
        .collect();
    kept.push('…');
    kept.into()
}

/// Everything but the description and the last line.
fn facts(kind: Kind, meeting: &Claimed, books: &[Cow<'_, str>], link: Option<&str>) -> String {
    let title = match kind {
        Kind::Announced => "Nouvelle rencontre du club",
    };
    let mut lines = vec![title.to_owned(), french_when(meeting.starts_at)];
    if let Some(place) = &meeting.place {
        lines.push(format!("Lieu\u{202f}: {place}"));
    }
    if let Some(link) = link {
        lines.push(format!("Lien\u{202f}: {link}"));
    }
    if !books.is_empty() {
        lines.push(format!("Au programme\u{202f}: {}", books.join(" · ")));
    }
    lines.join("\n")
}

/// The post of `kind`, within what Discord takes. The description is what gets
/// cut. Should the rest not fit either, long titles are cut, then a link too
/// long to give whole is left to the app.
pub(super) fn message(kind: Kind, meeting: &Claimed, books: &[String]) -> String {
    let whole: Vec<Cow<'_, str>> = books.iter().map(|b| b.as_str().into()).collect();
    let short: Vec<_> = books.iter().map(|b| cut(b, SHORT_TITLE)).collect();
    let link = meeting.link.as_deref();
    let ending = format!("\n\n{ANSWER}");
    let room = MAX_LENGTH - length(&ending);
    let mut text = facts(kind, meeting, &whole, link);
    if length(&text) > room {
        text = facts(kind, meeting, &short, link);
    }
    if length(&text) > room {
        text = facts(kind, meeting, &short, link.map(|_| "dans l’appli"));
    }
    if let Some(description) = &meeting.description {
        let left = room.saturating_sub(length(&text) + length("\n\n"));
        // Room for a character and the "…".
        if left > 2 {
            text.push_str("\n\n");
            text.push_str(&cut(description, left));
        }
    }
    text.push_str(&ending);
    text
}
