//! The text Shelf keeps: what a person typed is refused when it does not fit,
//! what a provider said is made to fit. NULs, which Postgres cannot store, are
//! refused in requests by [`crate::extract`] and dropped from providers here.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::error::ApiError;

/// Lower case and without accents, for matching what people wrote.
pub(crate) fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Typed text: trimmed, not blank, at most `max_chars` characters.
pub(crate) fn typed(raw: &str, max_chars: usize) -> Option<String> {
    let text = raw.trim();
    let ok = !text.is_empty() && text.chars().count() <= max_chars;
    ok.then(|| text.to_string())
}

/// A provider's text without the NULs Postgres cannot store.
pub(crate) fn without_nuls(raw: &str) -> String {
    raw.replace('\0', "")
}

/// A provider's text: without NULs, trimmed and cut to `max_chars`
/// characters. `None` if nothing is left.
pub(crate) fn provided(raw: &str, max_chars: usize) -> Option<String> {
    let text = without_nuls(raw);
    let cut: String = text.trim().chars().take(max_chars).collect();
    typed(&cut, max_chars)
}

/// The name of an Author or a Series.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct Name(String);

impl Name {
    /// The database's CHECKs say the same.
    const MAX_CHARS: usize = crate::limits::NAME_CHARS;

    /// What a person typed as `what`, or a 422.
    pub(crate) fn typed(raw: &str, what: &str) -> Result<Self, ApiError> {
        typed(raw, Self::MAX_CHARS).map(Self).ok_or_else(|| {
            ApiError::Validation(format!(
                "{what} must be 1 to {} characters",
                Self::MAX_CHARS
            ))
        })
    }

    /// What a provider answered.
    pub(crate) fn provided(raw: &str) -> Option<Self> {
        provided(raw, Self::MAX_CHARS).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn into_inner(self) -> String {
        self.0
    }
}
