//! The one server timer: runs what is due, then sleeps until the next due
//! instant, an hour, or a wake. A write that changes what is due wakes it
//! through [`AppState::timer_wake`], so no feature depends on this module.
//!
//! The next due instant lives only in memory, so Postgres is touched only at
//! boot, when something is due or to be tried again, after such a write and
//! once an hour.

use std::{panic::AssertUnwindSafe, time::Duration};

use futures_util::FutureExt;
use time::OffsetDateTime;

use crate::{discord, meetings, middleware, push, state::AppState};

/// The longest sleep: what recovers a lost wake or a failed send.
const SAFETY_TICK: Duration = Duration::from_hours(1);

/// The wait before the timer starts again after a panic. A job that always
/// panics then logs under 3,000 errors a month, of the 5,000 error reports the
/// free plan takes (ADR 0015).
const RESTART_DELAY: Duration = Duration::from_mins(15);

/// Run every job once at `Clock`'s now. The next instant something is due,
/// always after that now, so sleeping until it never spins.
///
/// A job is a function that runs what is due and answers its own next instant;
/// a new one is one more line here. A job logs its own errors.
///
/// Push receipts are read first, so that a phone they say is gone is not sent
/// to in the same run. They name no instant, so they never wake the database.
pub async fn run_due(state: &AppState) -> Option<OffsetDateTime> {
    push::read_receipts(state).await;
    [
        meetings::notifications::run_due(state).await,
        // Before the timed posts: it may empty the settings cache, and they
        // must be worked out from what is read after that.
        meetings::posts::run_due(state).await,
        discord::timed_posts::run_due(state).await,
    ]
    .into_iter()
    .flatten()
    .min()
}

/// Run the jobs for as long as the process lives, starting again after a panic.
/// Never awaited: what is being sent when the process exits, or a job panics, is
/// lost, its claim already taken.
pub async fn run(state: AppState) {
    supervise(|| keep_time(state.clone())).await;
}

/// Run `job`, and run it again after a delay each time it panics, which is
/// logged as an error. Returns only if `job` does.
pub async fn supervise<F: Future<Output = ()>>(job: impl Fn() -> F) {
    // What a job shares with the next run stays usable after a panic: the
    // locks a job can panic under are Tokio's or ignore poisoning.
    while let Err(panic) = AssertUnwindSafe(async { job().await }).catch_unwind().await {
        let panic = middleware::panic_message(panic.as_ref());
        tracing::error!(
            panic,
            error_kind = "panic",
            "the timer panicked, restarting it later"
        );
        // Not cut short by a wake, or writes would make it spin.
        tokio::time::sleep(RESTART_DELAY).await;
    }
}

async fn keep_time(state: AppState) {
    loop {
        let next = run_due(&state).await;
        let sleep = next.map_or(SAFETY_TICK, |at| {
            Duration::try_from(at - state.clock.now())
                .unwrap_or_default()
                .min(SAFETY_TICK)
        });
        // `notify_one` keeps a wake sent while the jobs ran.
        let _ = tokio::time::timeout(sleep, state.timer_wake.notified()).await;
    }
}
