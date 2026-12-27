//! What a push says, in French and in English, following "Words on
//! screen" in `PRODUCT.md`.
//! Times are Europe/Paris, the club's, whatever the phone's zone.

use std::borrow::Cow;

use serde_json::json;
use time::{Month, OffsetDateTime};

use super::{Kind, Scheduled};
use crate::{clock, language::Language, push};

/// Every word of a language: a key one of them lacks does not compile.
struct Words {
    announced: &'static str,
    changed: &'static str,
    cancelled: &'static str,
    answer_request: &'static str,
    reminder: &'static str,
    /// What a `changed` push puts before each new value, or says of one that
    /// was cleared or is too long to give.
    new_start: &'static str,
    new_place: &'static str,
    place_removed: &'static str,
    new_link: &'static str,
    link_removed: &'static str,
    link_changed: &'static str,
    /// Monday first.
    weekdays: [&'static str; 7],
    /// January first.
    months: [&'static str; 12],
    /// Between a date and its time.
    at: &'static str,
    /// The first day of a month.
    first: &'static str,
}

const FR: Words = Words {
    announced: "Nouvelle rencontre du club",
    changed: "Rencontre modifiée",
    cancelled: "Rencontre annulée",
    answer_request: "Tu viens à la rencontre\u{202f}?",
    reminder: "Rappel de rencontre",
    new_start: "Nouvelle date\u{202f}: ",
    new_place: "Nouveau lieu\u{202f}: ",
    place_removed: "Lieu retiré",
    new_link: "Nouveau lien\u{202f}: ",
    link_removed: "Lien retiré",
    link_changed: "Lien modifié",
    weekdays: [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ],
    months: [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    at: "à",
    first: "1er",
};

const EN: Words = Words {
    announced: "New book club meeting",
    changed: "Meeting changed",
    cancelled: "Meeting cancelled",
    answer_request: "Are you going to the meeting?",
    reminder: "Meeting reminder",
    new_start: "New date: ",
    new_place: "New place: ",
    place_removed: "Place removed",
    new_link: "New link: ",
    link_removed: "Link removed",
    link_changed: "Link changed",
    weekdays: [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ],
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    at: "at",
    first: "1",
};

fn words(language: Language) -> &'static Words {
    match language {
        Language::Fr => &FR,
        Language::En => &EN,
    }
}

/// "Jeudi 14 mars à 19:00".
fn when(at: OffsetDateTime, words: &Words) -> String {
    let at = clock::in_paris(at);
    let weekday = words.weekdays[usize::from(at.weekday().number_days_from_monday())];
    let day = match at.day() {
        1 => words.first.to_owned(),
        day => day.to_string(),
    };
    let month = words.months[usize::from(u8::from(at.month()) - u8::from(Month::January))];
    let mut letters = weekday.chars();
    let capital: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!(
        "{capital}{} {day} {month} {} {:02}:{:02}",
        letters.as_str(),
        words.at,
        at.hour(),
        at.minute(),
    )
}

// A message stays within the 4096 bytes Expo takes, counted as JSON writes it:
// these two, a place of 200 characters at six bytes each, and some 500 bytes for
// the rest.

/// The start as a Meeting post gives it.
pub(in crate::meetings) fn french_when(at: OffsetDateTime) -> String {
    when(at, &FR)
}

/// The longest link a push gives. Any ASCII link without a backslash or a quote
/// fits.
const MAX_LINK_BYTES: usize = 2_000;

/// The longest title or name a push gives; a longer one is cut short.
const MAX_SUBJECT_BYTES: usize = 300;

/// The bytes `text` takes inside a JSON string.
fn json_bytes(text: &str) -> usize {
    text.chars()
        .map(|c| match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            c if c < ' ' => 6,
            c => c.len_utf8(),
        })
        .sum()
}

/// `subject`, ending in "…" if it has to be cut.
fn shortened(subject: &str) -> Cow<'_, str> {
    if json_bytes(subject) <= MAX_SUBJECT_BYTES {
        return subject.into();
    }
    let mut room = MAX_SUBJECT_BYTES - '…'.len_utf8();
    let mut cut = String::new();
    for c in subject.chars() {
        let Some(left) = room.checked_sub(json_bytes(c.encode_utf8(&mut [0; 4]))) else {
            break;
        };
        room = left;
        cut.push(c);
    }
    cut.push('…');
    cut.into()
}

/// The start, the first book discussed and the place, those there are.
fn body(
    starts_at: OffsetDateTime,
    subject: Option<&str>,
    place: Option<&str>,
    words: &Words,
) -> String {
    let when = when(starts_at, words);
    join([Some(when.as_str()), subject, place])
}

fn join<'a>(parts: impl IntoIterator<Item = Option<&'a str>>) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// [`body`] naming what changed, each with its new value. The link is only
/// given when it changed.
fn changed_body(meeting: &Scheduled, subject: Option<&str>, words: &Words) -> String {
    let mut start = when(meeting.starts_at, words);
    if meeting.changed_start {
        start.insert_str(0, words.new_start);
    }
    let place = match (&meeting.place, meeting.changed_place) {
        (Some(place), true) => Some(format!("{}{place}", words.new_place)),
        (None, true) => Some(words.place_removed.to_owned()),
        (place, false) => place.clone(),
    };
    let link = meeting.changed_link.then(|| match &meeting.link {
        Some(link) if json_bytes(link) <= MAX_LINK_BYTES => format!("{}{link}", words.new_link),
        Some(_) => words.link_changed.to_owned(),
        None => words.link_removed.to_owned(),
    });
    join([
        Some(start.as_str()),
        subject,
        place.as_deref(),
        link.as_deref(),
    ])
}

fn title(kind: Kind, words: &Words) -> &'static str {
    match kind {
        Kind::Announced => words.announced,
        Kind::Changed => words.changed,
        Kind::Cancelled => words.cancelled,
        Kind::AnswerRequest => words.answer_request,
        Kind::Reminder => words.reminder,
    }
}

/// The Android channel a User switches the kind off with; a contract with the
/// app, as `@shelf/shared` has it.
fn channel(kind: Kind) -> &'static str {
    match kind {
        Kind::Announced | Kind::Changed | Kind::Cancelled => "meetings",
        Kind::AnswerRequest => "answer-requests",
        Kind::Reminder => "reminders",
    }
}

/// The push of `kind` for `meeting`; tapping it opens the Meeting.
pub(super) fn message(meeting: &Scheduled, kind: Kind, subject: Option<&str>) -> push::Message {
    let subject = subject.map(shortened);
    let subject = subject.as_deref();
    let text = |language| {
        let words = words(language);
        let body = match kind {
            Kind::Changed => changed_body(meeting, subject, words),
            _ => body(meeting.starts_at, subject, meeting.place.as_deref(), words),
        };
        push::Text {
            title: title(kind, words).to_owned(),
            body,
        }
    };
    push::Message {
        fr: text(Language::Fr),
        en: text(Language::En),
        channel_id: channel(kind),
        data: json!({ "meeting_id": meeting.id, "kind": kind }),
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn both_languages_have_every_word() {
        for words in [&FR, &EN] {
            let texts = [
                words.announced,
                words.changed,
                words.cancelled,
                words.answer_request,
                words.reminder,
                words.new_start,
                words.new_place,
                words.place_removed,
                words.new_link,
                words.link_removed,
                words.link_changed,
                words.at,
                words.first,
            ];
            for text in texts.iter().chain(&words.weekdays).chain(&words.months) {
                assert_ne!(text.trim(), "");
            }
        }
    }

    /// `DESIGN.md`: a narrow no-break space before `: ; ! ?`.
    #[test]
    fn french_puts_a_narrow_no_break_space_before_double_punctuation() {
        for text in [
            FR.announced,
            FR.changed,
            FR.cancelled,
            FR.answer_request,
            FR.reminder,
            FR.new_start,
            FR.new_place,
            FR.new_link,
        ] {
            for mark in [" :", " ;", " !", " ?"] {
                assert!(!text.contains(mark), "{text}");
            }
        }
    }

    #[test]
    fn the_start_is_written_as_paris_reads_it_on_both_sides_of_a_dst_change() {
        for (at, fr, en) in [
            // The clocks go forward on 31 March 2030.
            (
                datetime!(2030-03-30 18:00 UTC),
                "Samedi 30 mars à 19:00",
                "Saturday 30 March at 19:00",
            ),
            (
                datetime!(2030-03-31 18:00 UTC),
                "Dimanche 31 mars à 20:00",
                "Sunday 31 March at 20:00",
            ),
            // They go back on 27 October.
            (
                datetime!(2030-10-26 17:05 UTC),
                "Samedi 26 octobre à 19:05",
                "Saturday 26 October at 19:05",
            ),
            (
                datetime!(2030-10-27 17:05 UTC),
                "Dimanche 27 octobre à 18:05",
                "Sunday 27 October at 18:05",
            ),
            // Already the next day in Paris, the first of a month.
            (
                datetime!(2029-12-31 23:00 UTC),
                "Mardi 1er janvier à 00:00",
                "Tuesday 1 January at 00:00",
            ),
        ] {
            assert_eq!(when(at, &FR), fr);
            assert_eq!(when(at, &EN), en);
        }
    }

    #[test]
    fn the_last_instant_a_meeting_can_have_is_still_written() {
        assert!(when(datetime!(9999-12-31 23:59 UTC), &FR).contains("décembre"));
    }

    #[test]
    fn a_long_subject_is_cut_to_what_json_may_take() {
        assert_eq!(shortened("Dune"), "Dune");
        for c in ['a', 'é', '"', '\\', '\n', '\u{1}'] {
            let cut = shortened(&c.to_string().repeat(500)).into_owned();
            assert!(cut.ends_with('…'));
            let written = serde_json::to_string(&cut).unwrap().len() - 2;
            assert_eq!(written, json_bytes(&cut));
            assert!((MAX_SUBJECT_BYTES - 5..=MAX_SUBJECT_BYTES).contains(&written));
        }
    }

    #[test]
    fn the_body_names_the_book_between_the_start_and_the_place() {
        let at = datetime!(2030-03-14 18:00 UTC);
        assert_eq!(
            body(at, Some("Dune"), Some("Chez Léa"), &FR),
            "Jeudi 14 mars à 19:00 · Dune · Chez Léa"
        );
        assert_eq!(body(at, None, None, &EN), "Thursday 14 March at 19:00");
    }

    /// Held to the examples `club.ts` is held to.
    #[test]
    fn the_channels_are_those_the_app_creates() {
        let examples: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../packages/shared/src/rule-examples.json"
        ))
        .expect("rule-examples.json parses");
        for (kind, name) in [
            (Kind::Announced, "meetings"),
            (Kind::Changed, "meetings"),
            (Kind::Cancelled, "meetings"),
            (Kind::AnswerRequest, "answerRequests"),
            (Kind::Reminder, "reminders"),
        ] {
            assert_eq!(examples["pushChannels"][name], channel(kind), "{kind:?}");
        }
    }
}
