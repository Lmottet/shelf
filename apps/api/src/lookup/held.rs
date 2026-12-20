use std::{collections::HashMap, sync::Mutex, time::Duration};

use time::OffsetDateTime;

use super::MAX_HOLD;

/// Most entries held at once; beyond it new ones are simply not held.
const MAX_ENTRIES: usize = 1000;

/// A small in-memory store whose entries expire. Time comes from the caller's
/// `Clock`.
#[derive(Debug)]
pub struct Held<T>(Mutex<HashMap<String, (T, OffsetDateTime)>>);

impl<T> Default for Held<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T: Clone> Held<T> {
    /// Hold `value` for `ttl` (capped at [`MAX_HOLD`]); a zero TTL holds nothing.
    pub fn put(&self, key: &str, value: T, ttl: Duration, now: OffsetDateTime) {
        let ttl = ttl.min(MAX_HOLD);
        if ttl.is_zero() {
            return;
        }
        let mut entries = self.0.lock().expect("held entries lock");
        entries.retain(|_, (_, expires)| *expires > now);
        if entries.len() < MAX_ENTRIES || entries.contains_key(key) {
            entries.insert(key.to_string(), (value, now + ttl));
        }
    }

    pub fn get(&self, key: &str, now: OffsetDateTime) -> Option<T> {
        let entries = self.0.lock().expect("held entries lock");
        let (value, expires) = entries.get(key)?;
        (*expires > now).then(|| value.clone())
    }

    pub fn remove(&self, key: &str) {
        self.0.lock().expect("held entries lock").remove(key);
    }
}
