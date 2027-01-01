//! ISBN lookup: from a scanned ISBN to an Edition, or to a Google Books
//! candidate the User must confirm first.
//!
//! [`IsbnLookup`] owns everything in between: the order of the sources (shared
//! Edition, the miss table, Open Library and, for a French ISBN, the BnF at
//! once, then Google Books), the per-User limit, the overall deadline, the
//! spacing of outbound calls and what is held in memory. The handlers in `routes` only translate.
//! Nothing here ever changes anyone's Library.

use std::{
    collections::HashMap,
    pin::pin,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use sqlx::PgPool;
use tokio::time::{Instant, timeout_at};

use crate::{
    clock::Clock,
    config::Config,
    editions::{Edition, by_isbn, insert_shared},
    error::ApiError,
    ids::UserId,
    isbn::Isbn13,
    ratelimit::RateLimiter,
};

mod bnf;
mod covers;
mod google_books;
mod held;
mod open_library;
mod outbound;
pub(crate) mod routes;

use held::Held;

/// How long a recorded miss keeps providers from being asked again.
const MISS_TTL: time::Duration = time::Duration::days(7);
/// Longest anything from a provider is held in memory.
const MAX_HOLD: Duration = Duration::from_mins(10);
const MAX_AUTHORS: usize = 3;

pub(crate) use crate::editions::Candidate;

/// What a provider said.
#[derive(Debug, PartialEq, Eq)]
enum Answer<T> {
    Known(T),
    /// It answered, and does not know.
    Unknown,
    /// It could not answer (timeout, 5xx, refusal).
    Unavailable,
}

/// What a lookup came to.
#[derive(Debug)]
pub enum Resolved {
    Found(Edition),
    /// Google Books knows this ISBN-13. Not saved until the User confirms.
    NeedsConfirm(Isbn13, Candidate),
    NotFound,
    Unavailable,
}

pub struct IsbnLookup {
    db: PgPool,
    clock: Clock,
    deadline: Duration,
    per_user: RateLimiter,
    /// Their own allowance: looking for covers must not stop a User scanning.
    per_user_covers: RateLimiter,
    open_library: open_library::OpenLibrary,
    bnf: bnf::Bnf,
    google_books: google_books::GoogleBooks,
    /// Google's terms forbid permanent copies, so its hits wait here for the
    /// User's confirm, for as long as `Cache-Control` allows.
    to_confirm: Held<Candidate>,
    /// One lock per ISBN being asked about, so simultaneous scans of a new book
    /// cost one round of provider calls.
    asking: Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>,
}

impl std::fmt::Debug for IsbnLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IsbnLookup").finish_non_exhaustive()
    }
}

impl IsbnLookup {
    pub fn new(config: &Config, db: PgPool, clock: Clock, per_user: RateLimiter) -> Self {
        Self {
            db,
            deadline: config.isbn_lookup_deadline,
            per_user,
            per_user_covers: RateLimiter::lookup_default(),
            open_library: open_library::OpenLibrary::new(config, clock.clone()),
            bnf: bnf::Bnf::new(config, clock.clone(), config.isbn_lookup_deadline),
            google_books: google_books::GoogleBooks::new(config),
            to_confirm: Held::default(),
            asking: Mutex::default(),
            clock,
        }
    }

    /// Look `raw` up for `user`. A recent miss is trusted unless `retry_miss`.
    pub async fn resolve(
        &self,
        user: UserId,
        raw: &str,
        retry_miss: bool,
    ) -> Result<Resolved, ApiError> {
        let isbn = self.admit(user, raw)?;
        if let Some(known) = self.known(&isbn, retry_miss).await? {
            return Ok(known);
        }
        let start = Instant::now();
        let by = start + self.deadline;
        let turn = self.turn(&isbn);
        let Ok(_turn) = timeout_at(by, turn.lock()).await else {
            tracing::warn!("ISBN lookup gave up waiting for another of the same book");
            return Ok(Resolved::Unavailable);
        };
        // Whoever held the turn before may have found it.
        if let Some(known) = self.known(&isbn, retry_miss).await? {
            return Ok(known);
        }

        let hit = match in_time(by, self.ask_sources(&isbn, start)).await {
            Answer::Known(hit) => hit,
            Answer::Unknown => {
                self.record_miss(&isbn).await?;
                return Ok(Resolved::NotFound);
            }
            Answer::Unavailable => return Ok(Resolved::Unavailable),
        };
        match hit {
            Hit::Open(candidate) => {
                let edition = self.save(&isbn, &candidate, user).await?;
                Ok(Resolved::Found(edition))
            }
            Hit::Google(candidate, ttl) => {
                let now = self.clock.now();
                self.to_confirm.put(&isbn, candidate.clone(), ttl, now);
                self.forget_miss(&isbn).await?;
                Ok(Resolved::NeedsConfirm(isbn, candidate))
            }
        }
    }

    /// Save the Google Books candidate `user` was shown, or ask Google again
    /// if it is no longer held. An existing shared Edition wins.
    pub async fn confirm(&self, user: UserId, raw: &str) -> Result<Edition, ApiError> {
        let isbn = self.admit(user, raw)?;
        if let Some(edition) = by_isbn(&mut *self.db.acquire().await?, &isbn).await? {
            self.to_confirm.remove(&isbn);
            return Ok(edition);
        }
        let candidate = match self.to_confirm.get(&isbn, self.clock.now()) {
            Some(candidate) => candidate,
            None => match in_time(
                Instant::now() + self.deadline,
                self.google_books.find(&isbn),
            )
            .await
            {
                Answer::Known((candidate, _)) => candidate,
                Answer::Unknown => return Err(ApiError::NotFound),
                Answer::Unavailable => {
                    return Err(ApiError::Upstream("Google Books is unavailable".into()));
                }
            },
        };
        let edition = self.save(&isbn, &candidate, user).await?;
        self.to_confirm.remove(&isbn);
        Ok(edition)
    }

    /// Spend one of the User's lookups and normalise what they scanned.
    fn admit(&self, user: UserId, raw: &str) -> Result<Isbn13, ApiError> {
        self.per_user.check(&user.to_string())?;
        Isbn13::parse(raw)
            .ok_or_else(|| ApiError::Validation(format!("isbn must be {}", Isbn13::EXPECTED)))
    }

    /// The answer, if it takes no provider to give it.
    async fn known(&self, isbn: &Isbn13, retry_miss: bool) -> Result<Option<Resolved>, ApiError> {
        if let Some(edition) = by_isbn(&mut *self.db.acquire().await?, isbn).await? {
            return Ok(Some(Resolved::Found(edition)));
        }
        if !retry_miss && self.recently_missed(isbn).await? {
            return Ok(Some(Resolved::NotFound));
        }
        let held = self.to_confirm.get(isbn, self.clock.now());
        Ok(held.map(|candidate| Resolved::NeedsConfirm(isbn.clone(), candidate)))
    }

    fn turn(&self, isbn: &Isbn13) -> Arc<tokio::sync::Mutex<()>> {
        #[allow(clippy::expect_used, reason = "nothing panics while the lock is held")]
        let mut asking = self.asking.lock().expect("asking lock");
        if let Some(turn) = asking.get(isbn.as_str()).and_then(Weak::upgrade) {
            return turn;
        }
        asking.retain(|_, turn| turn.strong_count() > 0);
        let turn = Arc::default();
        asking.insert(isbn.to_string(), Arc::downgrade(&turn));
        turn
    }

    /// Google Books is only asked when neither Open Library nor the BnF has a
    /// hit. The ISBN is unknown only if every source asked says so.
    async fn ask_sources(&self, isbn: &Isbn13, start: Instant) -> Answer<Hit> {
        let open = match self.ask_open_data(isbn, start).await {
            Answer::Known(candidate) => return Answer::Known(Hit::Open(candidate)),
            Answer::Unknown => Answer::Unknown,
            Answer::Unavailable => Answer::Unavailable,
        };
        match self.google_books.find(isbn).await {
            Answer::Known((candidate, ttl)) => Answer::Known(Hit::Google(candidate, ttl)),
            Answer::Unknown => open,
            Answer::Unavailable => Answer::Unavailable,
        }
    }

    /// The sources whose data may be kept: Open Library and, for a French
    /// ISBN, the BnF, asked at once and combined when both have the book.
    /// Each waits for the other until the deadline; one that fails or is too
    /// slow leaves the other's answer as it is.
    async fn ask_open_data(&self, isbn: &Isbn13, start: Instant) -> Answer<Candidate> {
        // Each step gives up early enough to leave the next ones their time:
        // series and the Edition to be saved, the BnF also Google Books to be
        // asked when Open Library has no hit. Open Library is only cut short
        // when the BnF has the book.
        let by = |sixteenths| start + self.deadline * sixteenths / 16;
        let open_library = self.open_library.find(isbn, by(14), &self.db);
        if !isbn.is_french() {
            return open_library.await;
        }
        let mut open_library = pin!(open_library);
        let mut bnf = pin!(self.bnf.find(isbn));
        let (ours, theirs) = tokio::select! {
            biased;
            ours = &mut open_library => {
                let until = match ours {
                    Answer::Known(_) => by(15),
                    _ => by(12),
                };
                let theirs = timeout_at(until, bnf).await.unwrap_or_else(|_| {
                    tracing::warn!("BnF ran out of time");
                    Answer::Unavailable
                });
                (ours, theirs)
            }
            theirs = &mut bnf => {
                let ours = match theirs {
                    Answer::Known(_) => {
                        timeout_at(by(15), open_library).await.unwrap_or_else(|_| {
                            tracing::warn!("Open Library ran out of time");
                            Answer::Unavailable
                        })
                    }
                    _ => open_library.await,
                };
                (ours, theirs)
            }
        };
        match (ours, theirs) {
            (Answer::Known(ours), Answer::Known(theirs)) => {
                Answer::Known(theirs.combined_with(ours))
            }
            (Answer::Known(ours), _) => Answer::Known(ours),
            (_, Answer::Known(theirs)) => Answer::Known(theirs.alone()),
            (Answer::Unknown, Answer::Unknown) => Answer::Unknown,
            _ => Answer::Unavailable,
        }
    }

    /// Insert-or-ignore then re-read, so simultaneous scans of a new ISBN both
    /// succeed and share one row. An existing row (possibly Admin-locked) wins.
    async fn save(&self, isbn: &Isbn13, c: &Candidate, by: UserId) -> Result<Edition, ApiError> {
        let edition = insert_shared(&self.db, isbn, c, by, self.clock.now()).await?;
        self.forget_miss(isbn).await?;
        Ok(edition)
    }

    async fn recently_missed(&self, isbn: &Isbn13) -> Result<bool, ApiError> {
        let row = sqlx::query_scalar!(
            r#"SELECT true AS "hit!" FROM isbn_lookup_miss WHERE isbn13 = $1 AND missed_at > $2"#,
            isbn as &Isbn13,
            self.clock.now() - MISS_TTL,
        )
        .fetch_optional(&self.db)
        .await?;
        Ok(row.is_some())
    }

    async fn record_miss(&self, isbn: &Isbn13) -> Result<(), ApiError> {
        sqlx::query!(
            "INSERT INTO isbn_lookup_miss (isbn13, missed_at) VALUES ($1, $2)
             ON CONFLICT (isbn13) DO UPDATE SET missed_at = EXCLUDED.missed_at",
            isbn as &Isbn13,
            self.clock.now(),
        )
        .execute(&self.db)
        .await?;
        Ok(())
    }

    async fn forget_miss(&self, isbn: &Isbn13) -> Result<(), ApiError> {
        sqlx::query!(
            "DELETE FROM isbn_lookup_miss WHERE isbn13 = $1",
            isbn as &Isbn13
        )
        .execute(&self.db)
        .await?;
        Ok(())
    }
}

async fn in_time<T>(by: Instant, ask: impl Future<Output = Answer<T>>) -> Answer<T> {
    timeout_at(by, ask).await.unwrap_or_else(|_| {
        tracing::warn!("ISBN lookup ran out of time");
        Answer::Unavailable
    })
}

/// Where a hit came from decides what may be done with it.
enum Hit {
    /// Open data: saved at once.
    Open(Candidate),
    /// Only held, for this long, until the User confirms.
    Google(Candidate, Duration),
}

/// The first run of exactly four digits, as a year.
fn first_year(s: &str) -> Option<i32> {
    s.split(|c: char| !c.is_ascii_digit())
        .find(|run| run.len() == 4)
        .and_then(|run| run.parse().ok())
        .filter(|y| (1..=9999).contains(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_is_the_first_four_digit_run() {
        assert_eq!(first_year("October 1, 1988"), Some(1988));
        assert_eq!(first_year("20 Luglio 2026"), Some(2026));
        assert_eq!(first_year("1999-05-01"), Some(1999));
        assert_eq!(first_year("c1850"), Some(1850));
        assert_eq!(first_year("12345"), None);
        assert_eq!(first_year("May"), None);
        assert_eq!(first_year("0000"), None);
    }

    /// Simultaneous scans of an ISBN wait on one lock; locks nobody waits on
    /// are forgotten.
    #[tokio::test]
    async fn an_isbn_has_one_turn_for_as_long_as_someone_holds_it() {
        let env = |name: &str| {
            Some(
                match name {
                    "DATABASE_URL" => "postgres://localhost/unused",
                    "PUBLIC_API_URL" | "WEB_ORIGIN" => "http://localhost",
                    "OPEN_LIBRARY_CONTACT_EMAIL" | "ADMIN_EMAILS" => "a@example.com",
                    name if name.starts_with("GOOGLE_") && !name.ends_with("_URL") => "x",
                    _ => return None,
                }
                .to_string(),
            )
        };
        let lookup = IsbnLookup::new(
            &Config::from_lookup(&env).unwrap(),
            PgPool::connect_lazy("postgres://localhost/unused").unwrap(),
            Clock::real(),
            RateLimiter::lookup_default(),
        );
        let [a, b, c] = ["9780140328721", "9780804429573", "9782732487595"]
            .map(|isbn| Isbn13::parse(isbn).unwrap());

        let first = lookup.turn(&a);
        let other = lookup.turn(&b);
        assert!(Arc::ptr_eq(&first, &lookup.turn(&a)));
        drop(first);
        let _third = lookup.turn(&c);
        assert_eq!(lookup.asking.lock().unwrap().len(), 2, "a is forgotten");
        drop(other);
    }

    proptest::proptest! {
        #[test]
        fn no_publish_date_makes_the_year_panic(date in proptest::prelude::any::<String>()) {
            first_year(&date);
        }
    }
}
