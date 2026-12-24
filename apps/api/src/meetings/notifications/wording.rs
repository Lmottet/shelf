//! What a push says, in French and in English, with `GLOSSARY.md`'s terms.
//! Times are Europe/Paris, the club's, whatever the phone's zone.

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
    answer_request: "Serez-vous à la rencontre ?",
    reminder: "Rencontre demain",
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
    announced: "New book club Meeting",
    changed: "Meeting changed",
    cancelled: "Meeting cancelled",
    answer_request: "Are you going to the Meeting?",
    reminder: "Meeting tomorrow",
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

/// The start, the first book discussed and the place, those there are.
fn body(
    starts_at: OffsetDateTime,
    subject: Option<&str>,
    place: Option<&str>,
    words: &Words,
) -> String {
    let when = when(starts_at, words);
    [Some(when.as_str()), subject, place]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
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
pub(super) fn message(meeting: &Scheduled, kind: Kind) -> push::Message {
    // The first Reference's title or Series name, once a Meeting has them.
    let subject: Option<&str> = None;
    let text = |language| {
        let words = words(language);
        push::Text {
            title: title(kind, words).to_owned(),
            body: body(meeting.starts_at, subject, meeting.place.as_deref(), words),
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
                words.at,
                words.first,
            ];
            for text in texts.iter().chain(&words.weekdays).chain(&words.months) {
                assert_ne!(text.trim(), "");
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
    fn the_body_names_the_book_between_the_start_and_the_place() {
        let at = datetime!(2030-03-14 18:00 UTC);
        assert_eq!(
            body(at, Some("Dune"), Some("Chez Léa"), &FR),
            "Jeudi 14 mars à 19:00 · Dune · Chez Léa"
        );
        assert_eq!(body(at, None, None, &EN), "Thursday 14 March at 19:00");
    }
}
