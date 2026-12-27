//! A Meeting's start in words, which the pushes and the Meeting posts share.
//! Times are Europe/Paris, the club's, whatever the reader's zone.

use time::{Month, OffsetDateTime};

use crate::clock;

/// Every word of a date in a language.
pub(super) struct Words {
    /// Monday first.
    weekdays: [&'static str; 7],
    /// January first.
    months: [&'static str; 12],
    /// Between a date and its time.
    at: &'static str,
    /// The first day of a month.
    first: &'static str,
}

pub(super) const FR: Words = Words {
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

pub(super) const EN: Words = Words {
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

/// "Jeudi 14 mars à 19:00".
pub(super) fn when(at: OffsetDateTime, words: &Words) -> String {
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

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn both_languages_have_every_word() {
        for words in [&FR, &EN] {
            let texts = [words.at, words.first];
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
}
