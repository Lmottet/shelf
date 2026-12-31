//! A Post's permalink: how one is made from a title, and what a typed one must
//! look like.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The database's CHECK says the same.
const MAX_LEN: usize = crate::limits::POST_SLUG_CHARS;

/// The title in ASCII, lowercased, each run of anything else made into one
/// hyphen. A title that leaves nothing becomes `post`.
pub(super) fn from_title(title: &str) -> String {
    let mut slug = String::new();
    let mut gap = false;
    for c in title
        .to_lowercase()
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
    {
        // The letters that decomposing does not take apart.
        let ascii = match c {
            'œ' => "oe",
            'æ' => "ae",
            'ß' => "ss",
            'ø' => "o",
            'đ' => "d",
            'ł' => "l",
            c if c.is_ascii_alphanumeric() => {
                push(&mut slug, &mut gap, c.encode_utf8(&mut [0; 4]));
                continue;
            }
            _ => {
                gap = true;
                continue;
            }
        };
        push(&mut slug, &mut gap, ascii);
    }
    if slug.is_empty() {
        slug.push_str("post");
    }
    slug
}

fn push(slug: &mut String, gap: &mut bool, ascii: &str) {
    if *gap && !slug.is_empty() {
        slug.push('-');
    }
    *gap = false;
    slug.push_str(ascii);
}

/// The `n`th candidate for a generated slug: `base`, then `base-2`, `base-3`
/// and so on, `base` cut so that the suffix fits.
pub(super) fn candidate(base: &str, n: u32) -> String {
    let suffix = if n == 1 {
        String::new()
    } else {
        format!("-{n}")
    };
    // ASCII, so any byte offset is a character boundary.
    let cut = &base[..base.len().min(MAX_LEN - suffix.len())];
    format!("{}{suffix}", cut.trim_end_matches('-'))
}

/// Whether an Admin may type this slug.
pub(super) fn is_valid(slug: &str) -> bool {
    slug.len() <= MAX_LEN
        && slug.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::{candidate, from_title, is_valid};

    #[test]
    fn a_title_is_folded_to_ascii_words() {
        for (title, slug) in [
            ("Élévation", "elevation"),
            // Decomposed input: the accents are separate characters.
            ("E\u{301}le\u{301}vation", "elevation"),
            ("Œuvre complète", "oeuvre-complete"),
            ("Ægir & la Straße", "aegir-la-strasse"),
            ("  L'été, à Noël !  ", "l-ete-a-noel"),
            ("Tome 2 -- la suite...", "tome-2-la-suite"),
        ] {
            assert_eq!(from_title(title), slug, "{title}");
        }
    }

    #[test]
    fn a_title_that_leaves_nothing_is_post() {
        for title in ["???", "  ", "本"] {
            assert_eq!(from_title(title), "post", "{title}");
        }
    }

    #[test]
    fn a_candidate_fits_with_its_suffix() {
        assert_eq!(candidate("saga", 1), "saga");
        assert_eq!(candidate("saga", 2), "saga-2");
        let long = "a".repeat(100);
        assert_eq!(candidate(&long, 1), "a".repeat(80));
        assert_eq!(candidate(&long, 12), format!("{}-12", "a".repeat(77)));
        // The cut leaves no double hyphen.
        let cut_at_a_hyphen = format!("{}-b", "a".repeat(77));
        assert_eq!(
            candidate(&cut_at_a_hyphen, 2),
            format!("{}-2", "a".repeat(77))
        );
    }

    #[test]
    fn a_typed_slug_is_lowercase_words_joined_by_single_hyphens() {
        for ok in ["a", "tome-2", &"a".repeat(80)] {
            assert!(is_valid(ok), "{ok}");
        }
        for bad in ["", "-a", "a-", "a--b", "A", "é", "a b", &"a".repeat(81)] {
            assert!(!is_valid(bad), "{bad}");
        }
    }
}
