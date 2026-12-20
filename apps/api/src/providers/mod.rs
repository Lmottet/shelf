//! Book metadata providers, tried in order until one knows the ISBN.
//!
//! Open Library is first. Google Books (a later ticket) slots in as a second
//! entry in [`Providers::find`]; its hits live in a short in-memory cache
//! rather than being saved, so it will need its own outcome shape.

use std::fmt;

use crate::{
    config::Config,
    editions::{Format, Source},
};

mod open_library;
mod outbound;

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
    /// The provider answered and does not know this ISBN.
    NotFound,
    /// The provider could not answer (timeout, 5xx, refusal).
    Unavailable,
}

pub struct Providers {
    open_library: open_library::OpenLibrary,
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
        }
    }

    /// Ask each provider in turn. Not found only when every provider says so;
    /// if any could not answer and none found it, the answer is unavailable.
    pub async fn find(&self, isbn13: &str) -> Outcome {
        let mut unavailable = false;
        // Google Books joins the chain here, after Open Library.
        match self.open_library.find(isbn13).await {
            Outcome::Found(c) => return Outcome::Found(c),
            Outcome::NotFound => {}
            Outcome::Unavailable => unavailable = true,
        }
        if unavailable {
            Outcome::Unavailable
        } else {
            Outcome::NotFound
        }
    }
}
