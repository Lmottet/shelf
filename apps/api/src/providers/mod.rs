//! Book metadata providers, tried in order until one knows the ISBN.
//!
//! Open Library is first. Google Books is second; its hits are only held in a
//! short in-memory [`TransientCache`] until the User confirms, hence the
//! separate [`Outcome::FoundTransient`].

use std::{fmt, time::Duration};

use crate::{
    config::Config,
    editions::{Format, Source},
};

mod google_books;
mod open_library;
mod outbound;
mod transient;

pub use transient::TransientCache;

/// Metadata a provider returned for one ISBN, ready to become an Edition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub source: Source,
    pub title: String,
    pub authors: Vec<String>,
    pub cover_url: Option<String>,
    pub publication_year: Option<i32>,
    pub language: Option<String>,
    pub format: Format,
}

/// What one provider (or the whole chain) said.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Found(Candidate),
    /// A Google Books hit: not to be saved until the User confirms. The
    /// duration is how long Google lets it be held (zero: not at all).
    FoundTransient(Candidate, Duration),
    /// The provider answered and does not know this ISBN.
    NotFound,
    /// The provider could not answer (timeout, 5xx, refusal).
    Unavailable,
}

pub struct Providers {
    open_library: open_library::OpenLibrary,
    google_books: google_books::GoogleBooks,
}

impl fmt::Debug for Providers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers").finish_non_exhaustive()
    }
}

impl Providers {
    pub fn new(config: &Config) -> Self {
        Self {
            open_library: open_library::OpenLibrary::new(config),
            google_books: google_books::GoogleBooks::new(config),
        }
    }

    /// Ask Google Books alone (the confirm step, after a cached hit expired).
    pub async fn find_google(&self, isbn13: &str) -> Outcome {
        self.google_books.find(isbn13).await
    }

    /// Ask each provider in turn. Not found only when every provider says so;
    /// if any could not answer and none found it, the answer is unavailable.
    pub async fn find(&self, isbn13: &str) -> Outcome {
        let mut unavailable = false;
        match self.open_library.find(isbn13).await {
            hit @ Outcome::Found(_) => return hit,
            Outcome::FoundTransient(..) => {}
            Outcome::NotFound => {}
            Outcome::Unavailable => unavailable = true,
        }
        match self.google_books.find(isbn13).await {
            hit @ Outcome::FoundTransient(..) => return hit,
            Outcome::Found(_) | Outcome::NotFound => {}
            Outcome::Unavailable => unavailable = true,
        }
        if unavailable {
            Outcome::Unavailable
        } else {
            Outcome::NotFound
        }
    }
}
