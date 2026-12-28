//! ISBN-13: the identifier of a shared Edition.
//!
//! [`Isbn13::parse`] is the only way to get one, so every `Isbn13` in the
//! program is a 978/979 ISBN-13 with a valid check digit. Scanned or typed
//! input may carry hyphens or spaces, or be an ISBN-10; all of that is
//! normalised here, once.

use std::{fmt, ops::Deref};

/// A valid ISBN-13 (978 or 979 prefix, correct check digit), digits only.
#[derive(Debug, Clone, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct Isbn13(String);

impl Isbn13 {
    /// What to tell a User whose input is not an ISBN.
    pub const EXPECTED: &'static str = "a valid ISBN-13 (978 or 979) or ISBN-10";

    /// Normalise scanned or typed input: hyphens and spaces are dropped, a
    /// valid ISBN-10 is converted, and only 978/979 ISBN-13s pass.
    pub fn parse(input: &str) -> Option<Self> {
        let s: String = input
            .chars()
            .filter(|c| *c != '-' && !c.is_whitespace())
            .collect();
        match s.len() {
            13 if is_valid_isbn13(&s) => Some(Self(s)),
            10 => isbn10_to_13(&s).map(Self),
            _ => None,
        }
    }

    /// Published in French: the 978-2 and 979-10 ranges.
    pub(crate) fn is_french(&self) -> bool {
        self.0.starts_with("9782") || self.0.starts_with("97910")
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Deref for Isbn13 {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Isbn13 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_valid_isbn13(s: &str) -> bool {
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if s.len() != 13 || digits.len() != 13 || !s.starts_with("97") || !matches!(digits[2], 8 | 9) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { *d } else { d * 3 })
        .sum();
    sum.is_multiple_of(10)
}

fn isbn10_to_13(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if !b[..9].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let check = match b[9] {
        b'X' | b'x' => 10,
        d if d.is_ascii_digit() => u32::from(d - b'0'),
        _ => return None,
    };
    let sum: u32 = b[..9]
        .iter()
        .zip((2..=10).rev())
        .map(|(d, weight)| u32::from(d - b'0') * weight)
        .sum::<u32>()
        + check;
    if !sum.is_multiple_of(11) {
        return None;
    }
    let body = format!("978{}", &s[..9]);
    let total: u32 = body
        .bytes()
        .enumerate()
        .map(|(i, d)| u32::from(d - b'0') * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    Some(format!("{body}{}", (10 - total % 10) % 10))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn parsed(input: &str) -> Option<String> {
        Isbn13::parse(input).map(|i| i.to_string())
    }

    #[test]
    fn isbns_are_normalised_to_isbn13() {
        for (input, want) in [
            ("9780140328721", "9780140328721"),
            ("978-0-14-032872-1", "9780140328721"),
            ("0-14-032872-6", "9780140328721"),
            ("0140328726", "9780140328721"),
            // Check digit X (10): 080442957X is a valid ISBN-10.
            ("080442957X", "9780804429573"),
            ("080442957x", "9780804429573"),
        ] {
            assert_eq!(parsed(input).as_deref(), Some(want), "{input:?}");
        }
    }

    #[test]
    fn bad_isbns_are_refused() {
        for bad in [
            "",
            "9780140328722", // bad ISBN-13 check digit
            "0140328727",    // bad ISBN-10 check digit
            "9770140328720", // 977 prefix (ISSN), valid checksum or not
            "97801403287",   // wrong length
            "978014032872X", // X only valid in ISBN-10
            "abcdefghij",
            "01403287２6", // non-ASCII digit
            // Thirteen bytes, twelve digits that happen to sum to a multiple of 10.
            "978020000000X",
            "000000000;", // ';' is not a check digit, though ';' - '0' would fit
        ] {
            assert_eq!(parsed(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn an_isbn_reads_as_its_thirteen_digits() {
        let isbn = Isbn13::parse("978-0-14-032872-1").unwrap();
        assert_eq!(isbn.as_str(), "9780140328721");
        assert_eq!(&*isbn, "9780140328721");
    }

    /// A valid ISBN-10: nine digits and the check digit they call for.
    fn isbn10() -> impl Strategy<Value = String> {
        "[0-9]{9}".prop_map(|body| {
            let sum: u32 = body
                .chars()
                .zip((2..=10).rev())
                .map(|(d, weight)| d.to_digit(10).unwrap() * weight)
                .sum();
            match (11 - sum % 11) % 11 {
                10 => format!("{body}X"),
                check => format!("{body}{check}"),
            }
        })
    }

    proptest! {
        #[test]
        fn every_valid_isbn10_becomes_a_valid_isbn13(isbn in isbn10()) {
            let converted = parsed(&isbn).expect("a valid ISBN-10");
            prop_assert!(is_valid_isbn13(&converted), "{converted}");
            prop_assert_eq!(&converted[..12], format!("978{}", &isbn[..9]));
        }

        #[test]
        fn normalising_twice_changes_nothing(isbn in isbn10()) {
            let once = parsed(&isbn).unwrap();
            prop_assert_eq!(parsed(&once), Some(once.clone()));
        }

        #[test]
        fn hyphens_and_spaces_do_not_change_the_result(
            // Both valid ISBNs and near misses.
            digits in prop_oneof![isbn10(), "97[89][0-9]{10}", "[0-9]{9,14}"],
            separators in prop::collection::vec("[- ]{0,2}", 15),
        ) {
            let spaced: String = digits
                .chars()
                .zip(&separators)
                .flat_map(|(d, s)| s.chars().chain([d]))
                .collect();
            prop_assert_eq!(parsed(&spaced), parsed(&digits));
        }

        #[test]
        fn no_input_makes_the_parser_panic(
            input in prop_oneof![any::<String>(), "[0-9Xx é２-]{8,16}"],
        ) {
            if let Some(isbn) = parsed(&input) {
                prop_assert!(is_valid_isbn13(&isbn), "{isbn}");
            }
        }
    }
}
