use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use time::OffsetDateTime;

use super::MAX_HOLD;

/// Each value with the moment it expires.
type Entries<T> = HashMap<String, (T, OffsetDateTime)>;

/// Most entries held at once; beyond it new ones are simply not held.
const MAX_ENTRIES: usize = 1000;

/// A small in-memory store whose entries expire. Time comes from the caller's
/// `Clock`.
#[derive(Debug)]
pub(super) struct Held<T>(Mutex<Entries<T>>);

impl<T> Default for Held<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T: Clone> Held<T> {
    /// Hold `value` for `ttl` (capped at [`MAX_HOLD`]); a zero TTL holds nothing.
    pub(super) fn put(&self, key: &str, value: T, ttl: Duration, now: OffsetDateTime) {
        let ttl = ttl.min(MAX_HOLD);
        if ttl.is_zero() {
            return;
        }
        let mut entries = self.entries();
        entries.retain(|_, (_, expires)| *expires > now);
        if entries.len() < MAX_ENTRIES || entries.contains_key(key) {
            entries.insert(key.to_string(), (value, now + ttl));
        }
    }

    pub(super) fn get(&self, key: &str, now: OffsetDateTime) -> Option<T> {
        let entries = self.entries();
        let (value, expires) = entries.get(key)?;
        (*expires > now).then(|| value.clone())
    }

    pub(super) fn remove(&self, key: &str) {
        self.entries().remove(key);
    }

    #[allow(clippy::expect_used, reason = "nothing panics while the lock is held")]
    fn entries(&self) -> MutexGuard<'_, Entries<T>> {
        self.0.lock().expect("held entries lock")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_value_is_held_until_its_expiry_and_no_longer() {
        let held = Held::default();
        let start = OffsetDateTime::UNIX_EPOCH;
        held.put("a", 1, 10 * SECOND, start);
        assert_eq!(held.get("a", start + 9 * SECOND), Some(1));
        assert_eq!(held.get("a", start + 10 * SECOND), None);
        held.remove("a");
        assert_eq!(held.get("a", start), None);
    }

    #[test]
    fn putting_drops_the_expired_entries_and_keeps_the_live_ones() {
        let held = Held::default();
        let start = OffsetDateTime::UNIX_EPOCH;
        held.put("short", 1, 10 * SECOND, start);
        held.put("long", 2, 60 * SECOND, start);
        held.put("new", 3, 60 * SECOND, start + 10 * SECOND);
        let entries = held.0.lock().unwrap();
        let mut keys: Vec<&str> = entries.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["long", "new"]);
    }

    #[test]
    fn a_full_store_takes_no_new_key_but_still_updates_one_it_holds() {
        let held = Held::default();
        let now = OffsetDateTime::UNIX_EPOCH;
        for i in 0..MAX_ENTRIES {
            held.put(&i.to_string(), 1, SECOND, now);
        }
        held.put("one too many", 2, SECOND, now);
        assert_eq!(held.get("one too many", now), None);
        held.put("0", 3, SECOND, now);
        assert_eq!(held.get("0", now), Some(3));
    }
}
