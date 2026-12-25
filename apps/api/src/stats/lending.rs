//! The Loans a Library's owner gave to other Users.

use sqlx::PgPool;
use time::Date;

use crate::{clock, ids::UserId};

/// The day of each Loan `owner` made to a User who is still named on it,
/// returned or not: the day it started, else the day, in Paris, it was
/// recorded. By that day, then in the order they were recorded.
pub(super) async fn given(db: &PgPool, owner: UserId) -> Result<Vec<Date>, sqlx::Error> {
    let loans = sqlx::query!(
        "SELECT started_on, created_at
         FROM loans
         WHERE user_id = $1 AND direction = 'lent' AND borrower_id IS NOT NULL
         ORDER BY created_at, id",
        owner.get(),
    )
    .fetch_all(db)
    .await?;
    let mut days: Vec<Date> = loans
        .into_iter()
        .map(|loan| {
            loan.started_on
                .unwrap_or_else(|| clock::in_paris(loan.created_at).date())
        })
        .collect();
    days.sort();
    Ok(days)
}
