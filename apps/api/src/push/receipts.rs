//! What is still to be heard of the messages Expo accepted: their tickets, held
//! in memory until the receipts are read, and lost on restart. Reading them
//! touches the database only when a phone is to be forgotten.

use std::sync::{Mutex, MutexGuard, PoisonError};

use time::{Duration, OffsetDateTime};

use super::{Recipient, expo::ErrorCode, forget};
use crate::state::AppState;

/// How long Expo takes to have the receipt.
const DELAY: Duration = Duration::minutes(15);
/// How long Expo keeps it.
const KEPT: Duration = Duration::hours(24);

/// One accepted message. No `Debug`: its phone's token.
pub(super) struct Ticket {
    /// The receipt's id.
    pub(super) id: String,
    pub(super) sent_at: OffsetDateTime,
    pub(super) phone: Recipient,
}

/// The tickets whose receipts are not read yet.
#[derive(Default)]
pub(super) struct Awaiting(Mutex<Vec<Ticket>>);

impl Awaiting {
    pub(super) fn add(&self, tickets: impl IntoIterator<Item = Ticket>) {
        self.lock().extend(tickets);
    }

    /// Take those whose receipt is to be asked for at `now`, and drop those
    /// Expo no longer has.
    fn take_due(&self, now: OffsetDateTime) -> Vec<Ticket> {
        let mut waiting = self.lock();
        waiting.retain(|t| now - t.sent_at < KEPT);
        let (due, early) = waiting.drain(..).partition(|t| now - t.sent_at >= DELAY);
        *waiting = early;
        due
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Ticket>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The timer's job: read the receipts that are due. Those Expo does not give
/// yet are asked for again at a later run. It names no next instant: a later
/// wake or the hourly tick is soon enough.
pub(crate) async fn read_receipts(state: &AppState) {
    let Some(expo) = &state.push else {
        return;
    };
    let due = expo.awaiting.take_due(state.clock.now());
    if due.is_empty() {
        return;
    }
    let ids: Vec<_> = due.iter().map(|t| t.id.as_str()).collect();
    let receipts = expo.receipts(&ids).await;
    let mut unanswered = Vec::new();
    let mut gone = Vec::new();
    for ticket in due {
        match receipts.get(&ticket.id) {
            None => unanswered.push(ticket),
            Some(Ok(())) => {}
            Some(Err(ErrorCode::DeviceNotRegistered)) => gone.push(ticket.phone),
            Some(Err(code)) if code.ours() => tracing::error!(
                user_id = %ticket.phone.user_id,
                error_kind = ?code,
                "a push was not delivered"
            ),
            Some(Err(code)) => tracing::warn!(
                user_id = %ticket.phone.user_id,
                error = ?code,
                "a push was not delivered"
            ),
        }
    }
    expo.awaiting.add(unanswered);
    forget(state, &gone).await;
}
