//! Email addresses: how Invitations, Admin emails and Google identities are
//! matched.
//!
//! Matching is case-insensitive without alias normalisation (`a.b+x@gmail` and
//! `ab@gmail` stay different), so an [`Email`] is the trimmed, lower-cased
//! address. The shape check is deliberately loose: Google verifies the real
//! address, this only stops obvious typos.

use std::{fmt, ops::Deref};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Email(String);

/// Written by hand: an address is personal data.
impl fmt::Debug for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Email").finish_non_exhaustive()
    }
}

impl Email {
    pub fn parse(raw: &str) -> Option<Self> {
        let email = raw.trim().to_lowercase();
        let (local, domain) = email.split_once('@')?;
        let ok = email.len() <= 254
            && !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains('@')
            && !email.chars().any(|c| c.is_whitespace() || c.is_control());
        ok.then_some(Self(email))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Deref for Email {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_are_trimmed_and_lower_cased_but_not_alias_normalised() {
        let e = Email::parse("  Ann.Smith+books@Example.COM ").unwrap();
        assert_eq!(e.as_str(), "ann.smith+books@example.com");
    }

    #[test]
    fn obvious_non_emails_are_refused() {
        for bad in [
            "",
            "ann",
            "@example.com",
            "ann@example",
            "ann@.example.com",
            "ann@example.com.",
            "ann@ex@ample.com",
            "ann smith@example.com",
        ] {
            assert_eq!(Email::parse(bad), None, "{bad:?}");
        }
    }
}
