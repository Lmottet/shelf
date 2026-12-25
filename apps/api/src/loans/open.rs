//! One Library Item is in one open Loan at most, whichever side of it the item
//! is on: its owner's own Loan, lent or received, or another User's Loan linked
//! to it as borrowed. Returned Loans are history and any number of them may
//! name the item.
//!
//! The one place that asks. It never calls `items`, so that both `items` and
//! `loans` may.

use sqlx::PgConnection;

use crate::{error::ApiError, ids::LibraryItemId};

/// Whether an open Loan is on the item. Ask with the item locked: the answer
/// is read by a statement of its own, so it sees a Loan committed while the
/// lock was waited for.
pub(crate) async fn on_item(db: &mut PgConnection, item: LibraryItemId) -> Result<bool, ApiError> {
    let open = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM loans
                          WHERE (library_item_id = $1 OR borrower_item_id = $1)
                            AND returned_on IS NULL) AS "open!""#,
        item.get(),
    )
    .fetch_one(db)
    .await?;
    Ok(open)
}
