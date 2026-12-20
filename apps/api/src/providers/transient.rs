use std::{collections::HashMap, sync::Mutex, time::Duration};

use time::OffsetDateTime;

use super::Candidate;

/// Most entries held at once; beyond it new hits are simply not cached (the
/// confirm step then re-queries).
const MAX_ENTRIES: usize = 1000;
/// Longest a hit is held whatever Google's `Cache-Control` allows.
pub const MAX_TTL: Duration = Duration::from_secs(10 * 60);

/// Short-lived, in-memory holding area for Google Books hits, keyed by
/// ISBN-13. Google's terms forbid permanent copies, so nothing here is saved
/// until the User confirms. Time comes from the caller's `Clock`.
#[derive(Debug, Default)]
pub struct TransientCache {
    entries: Mutex<HashMap<String, (Candidate, OffsetDateTime)>>,
}

impl TransientCache {
    /// Hold `candidate` for `ttl` (capped at [`MAX_TTL`]); a zero TTL holds nothing.
    pub fn put(&self, isbn13: &str, candidate: Candidate, ttl: Duration, now: OffsetDateTime) {
        let ttl = ttl.min(MAX_TTL);
        if ttl.is_zero() {
            return;
        }
        let mut entries = self.entries.lock().expect("transient cache lock");
        entries.retain(|_, (_, expires)| *expires > now);
        if entries.len() >= MAX_ENTRIES && !entries.contains_key(isbn13) {
            return;
        }
        entries.insert(isbn13.to_string(), (candidate, now + ttl));
    }

    pub fn get(&self, isbn13: &str, now: OffsetDateTime) -> Option<Candidate> {
        let mut entries = self.entries.lock().expect("transient cache lock");
        match entries.get(isbn13) {
            Some((c, expires)) if *expires > now => Some(c.clone()),
            Some(_) => {
                entries.remove(isbn13);
                None
            }
            None => None,
        }
    }

    pub fn remove(&self, isbn13: &str) {
        self.entries
            .lock()
            .expect("transient cache lock")
            .remove(isbn13);
    }
}
