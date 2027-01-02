//! Loans: a book passing between two people, lent from an owned Library Item or
//! received on a borrowed one. The other person is another User (an in-app
//! Loan, on a lent item only) or a name. An item keeps its past Loans and has at
//! most one open. Whoever reads a Library reads its items' Loans, typed names
//! included, through [`list_library_item_loans`].
//!
//! An in-app Loan is one record on the lender's lent item, naming the borrower,
//! and either of them records it: the lender on their item, or the borrower on
//! their borrowed one, which the Loan is then linked to. Either reads it,
//! returns it, corrects its dates, reopens or deletes it; only the lender says
//! who it is with. The borrower also adds its Edition to their own Library.
//! Those queries name the User in their own WHERE clause, and a borrower is
//! answered with nothing of the lender's item but its Edition, though their
//! writes check and lock that item. Every other query outside the viewer's read
//! names the owner, and anyone else gets the same 404 as for a missing item or
//! Loan.
//!
//! Lock order: the User a Loan names (both, when the borrower records it), then
//! item rows in id order, then Loans.
//! Removing a User keeps it: them, then (a trigger) their items and the Loans
//! on those or naming them, each set in id order.

pub(crate) mod open;

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    day::Day,
    editions::{self, Edition},
    error::{ApiError, Problem, on_constraint},
    extract::{Json, Patch, Path},
    ids::{EditionId, LibraryId, LibraryItemId, LoanId, UserId},
    items::{self, OwnLibraryItem, Ownership, lock_own_item, require_item_in, require_own_item},
    libraries,
    state::AppState,
    text,
    users::UserName,
};

const MAX_NAME_CHARS: usize = crate::limits::BORROWER_NAME_CHARS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
// The doc comment is the contract's description.
/// Which way the book went: out of the owner's hands, or into them.
pub(crate) enum LoanDirection {
    /// Lent from an owned item.
    Lent,
    /// Received on a borrowed item.
    Received,
}

impl LoanDirection {
    /// The only Loan an item of this ownership can have open.
    fn of(ownership: Ownership) -> Option<Self> {
        match ownership {
            Ownership::Owned => Some(Self::Lent),
            Ownership::Borrowed => Some(Self::Received),
            Ownership::Wishlist => None,
        }
    }
}

/// A Loan on one of your own Library Items.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnLoan {
    id: Uuid,
    library_item_id: Uuid,
    edition: Edition,
    direction: LoanDirection,
    /// The User borrowing, or null when `name` says who.
    borrower: Option<UserName>,
    /// The name of someone outside the app, as you typed it, or the last
    /// display name of a borrower who has since been removed.
    name: Option<String>,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null means the Loan is open.
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Option<Day>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// The User at the other end of a Loan.
#[derive(Serialize, ToSchema)]
pub(crate) struct LoanUser {
    id: Uuid,
    /// Read live; null when they have not picked one.
    display_name: Option<String>,
}

/// A Loan on an item of any Library, as a viewer sees it. The Edition is the
/// item's.
#[derive(Serialize, ToSchema)]
pub(crate) struct ItemLoan {
    id: Uuid,
    /// It is one of your own Loans, recorded on an item of yours whichever of
    /// you entered it: you say who it is with, and it goes with your item.
    is_own: bool,
    /// `lent` from the item, or `received` on it.
    direction: LoanDirection,
    /// Who borrowed it, or lent it; null when `name` says who.
    user: Option<LoanUser>,
    /// The name of someone outside the app, as the item's owner typed it, or
    /// the last display name of a borrower who has since been removed.
    name: Option<String>,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null means the Loan is open.
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Option<Day>,
}

/// A Loan in which a User lent you a book, whichever of you recorded it.
/// Nothing of their Library comes with it but the Edition.
#[derive(Serialize, ToSchema)]
pub(crate) struct BorrowedLoan {
    id: Uuid,
    edition: Edition,
    /// The User who lent the book.
    lender: LoanUser,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null means the Loan is open.
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Option<Day>,
    /// Your own Library Item linked to this Loan, or null.
    borrowed_item_id: Option<Uuid>,
}

/// A Loan in the shape of whoever asked: its lender's or its borrower's.
#[derive(Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum PartyLoan {
    Lender(OwnLoan),
    Borrower(BorrowedLoan),
}

/// `user`'s Loans, of one item or one Loan if asked: the open ones first, then
/// by return date, latest first.
async fn own_loans(
    db: &mut sqlx::PgConnection,
    user: UserId,
    item: Option<LibraryItemId>,
    loan: Option<LoanId>,
) -> Result<Vec<OwnLoan>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT l.id, l.library_item_id, i.edition_id,
                  l.direction AS "direction: LoanDirection", l.counterparty_name,
                  l.started_on AS "started_on: Day", l.returned_on AS "returned_on: Day",
                  l.created_at, u.id AS "borrower_id?",
                  u.display_name::text AS borrower_name
           FROM loans l
           JOIN library_items i ON i.id = l.library_item_id
           LEFT JOIN users u ON u.id = l.borrower_id
           WHERE l.user_id = $1
             AND ($2::uuid IS NULL OR l.library_item_id = $2)
             AND ($3::uuid IS NULL OR l.id = $3)
           ORDER BY l.returned_on DESC NULLS FIRST, l.created_at DESC, l.id DESC"#,
        user.get(),
        item.map(LibraryItemId::get),
        loan.map(LoanId::get),
    )
    .fetch_all(&mut *db)
    .await?;
    let edition_ids: Vec<_> = rows.iter().map(|r| r.edition_id).collect();
    let editions = editions::by_ids(db, &edition_ids).await?;
    rows.into_iter()
        .map(|r| {
            let edition = edition_of(&editions, r.edition_id)?;
            Ok(OwnLoan {
                id: r.id,
                library_item_id: r.library_item_id,
                edition,
                direction: r.direction,
                borrower: r
                    .borrower_id
                    .zip(r.borrower_name)
                    .map(|(id, display_name)| UserName { id, display_name }),
                name: r.counterparty_name,
                started_on: r.started_on,
                returned_on: r.returned_on,
                created_at: r.created_at,
            })
        })
        .collect()
}

async fn own_loan(
    db: &mut sqlx::PgConnection,
    user: UserId,
    loan: LoanId,
) -> Result<OwnLoan, ApiError> {
    own_loans(db, user, None, Some(loan))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

/// The Loan in the shape of whoever asked: `lender`'s own, or the one they were
/// lent.
async fn as_party(
    db: &mut PgConnection,
    user: UserId,
    lender: UserId,
    loan: LoanId,
) -> Result<PartyLoan, ApiError> {
    if user == lender {
        return Ok(PartyLoan::Lender(own_loan(db, user, loan).await?));
    }
    let loan = borrowed_loans(db, user, Some(loan)).await?.pop();
    Ok(PartyLoan::Borrower(loan.ok_or(ApiError::NotFound)?))
}

/// The in-app Loans naming `borrower`, or one of them: the open ones first,
/// then by return date, latest first. Reads nothing of the lender's item but
/// which Edition it is.
async fn borrowed_loans(
    db: &mut sqlx::PgConnection,
    borrower: UserId,
    loan: Option<LoanId>,
) -> Result<Vec<BorrowedLoan>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT l.id, i.edition_id, u.id AS lender_id,
                  u.display_name::text AS lender_name,
                  l.started_on AS "started_on: Day", l.returned_on AS "returned_on: Day",
                  l.borrower_item_id
           FROM loans l
           JOIN library_items i ON i.id = l.library_item_id
           JOIN users u ON u.id = l.user_id
           WHERE l.borrower_id = $1 AND ($2::uuid IS NULL OR l.id = $2)
           ORDER BY l.returned_on DESC NULLS FIRST, l.created_at DESC, l.id DESC"#,
        borrower.get(),
        loan.map(LoanId::get),
    )
    .fetch_all(&mut *db)
    .await?;
    let edition_ids: Vec<_> = rows.iter().map(|r| r.edition_id).collect();
    let editions = editions::by_ids(db, &edition_ids).await?;
    rows.into_iter()
        .map(|r| {
            Ok(BorrowedLoan {
                id: r.id,
                edition: edition_of(&editions, r.edition_id)?,
                lender: LoanUser {
                    id: r.lender_id,
                    display_name: r.lender_name,
                },
                started_on: r.started_on,
                returned_on: r.returned_on,
                borrowed_item_id: r.borrower_item_id,
            })
        })
        .collect()
}

/// Two Loans can share an Edition, so it is copied out.
fn edition_of(editions: &HashMap<Uuid, Edition>, id: Uuid) -> Result<Edition, ApiError> {
    editions
        .get(&id)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("item refers to a missing Edition").into())
}

/// What a Loan holds that a change to it depends on.
struct Stored {
    direction: LoanDirection,
    borrower_id: Option<UserId>,
    borrower_item_id: Option<LibraryItemId>,
    counterparty_name: Option<String>,
    started_on: Option<Day>,
    returned_on: Option<Day>,
}

impl Stored {
    /// Put the Loan in `with`'s name. The linked item stays only with the same
    /// borrower.
    fn name_counterparty(&mut self, with: Counterparty) {
        let (borrower, name) = with.into_parts();
        if borrower != self.borrower_id {
            self.borrower_item_id = None;
        }
        self.borrower_id = borrower;
        self.counterparty_name = name;
    }
}

/// The Loan `user` lent or was lent, locked until the transaction ends.
async fn lock_loan(db: &mut PgConnection, user: UserId, loan: LoanId) -> Result<Stored, ApiError> {
    let row = sqlx::query!(
        r#"SELECT direction AS "direction: LoanDirection", borrower_id, borrower_item_id,
                  counterparty_name, started_on AS "started_on: Day",
                  returned_on AS "returned_on: Day"
           FROM loans WHERE id = $1 AND (user_id = $2 OR borrower_id = $2)
           FOR UPDATE"#,
        loan.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Stored {
        direction: row.direction,
        borrower_id: row.borrower_id.map(UserId::from),
        borrower_item_id: row.borrower_item_id.map(LibraryItemId::from),
        counterparty_name: row.counterparty_name,
        started_on: row.started_on,
        returned_on: row.returned_on,
    })
}

/// Who a request says a Loan is with.
enum Counterparty {
    User(UserId),
    Name(String),
}

impl Counterparty {
    /// As the Loan stores it: a User or a typed name, never both.
    fn into_parts(self) -> (Option<UserId>, Option<String>) {
        match self {
            Self::User(borrower) => (Some(borrower), None),
            Self::Name(name) => (None, Some(name)),
        }
    }
}

/// What `borrower_id` and `name` say, if either is there.
fn counterparty(
    borrower: Option<UserId>,
    name: Option<&str>,
) -> Result<Option<Counterparty>, ApiError> {
    match (borrower, name) {
        (Some(_), Some(_)) => Err(ApiError::Validation(
            "give borrower_id or name, not both".into(),
        )),
        (Some(user), None) => Ok(Some(Counterparty::User(user))),
        (None, Some(name)) => Ok(Some(Counterparty::Name(typed_name(name)?))),
        (None, None) => Ok(None),
    }
}

/// Keep a User with a display name from being removed until the transaction
/// ends. False if there is none.
async fn hold_user(db: &mut PgConnection, user: UserId) -> Result<bool, ApiError> {
    let held = sqlx::query_scalar!(
        "SELECT id FROM users WHERE id = $1 AND display_name IS NOT NULL FOR KEY SHARE",
        user.get(),
    )
    .fetch_optional(db)
    .await?;
    Ok(held.is_some())
}

/// The rule for naming another User on a Loan, in `field`.
async fn require_nameable(
    db: &mut PgConnection,
    user: UserId,
    field: &str,
    named: UserId,
) -> Result<(), ApiError> {
    if named == user {
        return Err(ApiError::Validation(format!("{field} cannot be yourself")));
    }
    let in_circle = sqlx::query_scalar!(
        r#"SELECT in_circle($1, $2) AS "in_circle!""#,
        user.get(),
        named.get(),
    )
    .fetch_one(&mut *db)
    .await?;
    if !(in_circle && hold_user(db, named).await?) {
        return Err(ApiError::Validation(format!(
            "{field} must be a User of your Circle with a display name"
        )));
    }
    Ok(())
}

/// A received Loan on the books is from someone outside the app: one from a User
/// is a lent Loan on their item.
fn check_direction(direction: LoanDirection, names_a_user: bool) -> Result<(), ApiError> {
    if names_a_user && direction == LoanDirection::Received {
        return Err(ApiError::Validation(
            "borrower_id is only for a lent Loan".into(),
        ));
    }
    Ok(())
}

/// Why `borrower`'s item cannot stay linked to a reopened Loan, if it cannot: it
/// is no longer borrowed, or is in another open Loan.
///
/// The Loan is held by now, so this never waits for the item. The reopen has
/// already locked the item it saw linked; one linked since is free unless its
/// owner is changing it this instant, and then it counts as no longer borrowed.
async fn why_unlink(
    db: &mut PgConnection,
    borrower: UserId,
    item: LibraryItemId,
) -> Result<Option<ApiError>, ApiError> {
    let ownership = sqlx::query_scalar!(
        r#"SELECT ownership AS "ownership: Ownership" FROM library_items
           WHERE id = $1 AND user_id = $2
           FOR NO KEY UPDATE SKIP LOCKED"#,
        item.get(),
        borrower.get(),
    )
    .fetch_optional(&mut *db)
    .await?;
    if ownership != Some(Ownership::Borrowed) {
        return Ok(Some(ApiError::LOAN_NEEDS_OWNERSHIP));
    }
    // A statement of its own, after the lock.
    Ok(open::on_item(db, item)
        .await?
        .then_some(ApiError::LOAN_OPEN))
}

/// Lock an item that may have been removed meanwhile: what it is, if it is
/// still there.
async fn lock_if_there(
    db: &mut PgConnection,
    owner: UserId,
    item: LibraryItemId,
) -> Result<Option<Ownership>, ApiError> {
    match lock_own_item(db, owner, item).await {
        Ok(ownership) => Ok(Some(ownership)),
        Err(ApiError::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Lock the item a write is about and the other side's, if it has one, in id
/// order. The other may have been removed meanwhile.
async fn lock_items(
    db: &mut PgConnection,
    (owner, item): (UserId, LibraryItemId),
    other: Option<(UserId, LibraryItemId)>,
) -> Result<(Ownership, Option<Ownership>), ApiError> {
    let first = other.filter(|(_, other)| other.get() < item.get());
    let mut theirs = None;
    if let Some((owner, other)) = first {
        theirs = lock_if_there(db, owner, other).await?;
    }
    let ownership = lock_own_item(db, owner, item).await?;
    if let Some((owner, other)) = other.filter(|_| first.is_none()) {
        theirs = lock_if_there(db, owner, other).await?;
    }
    Ok((ownership, theirs))
}

fn typed_name(raw: &str) -> Result<String, ApiError> {
    text::typed(raw, MAX_NAME_CHARS)
        .filter(|name| !name.chars().any(char::is_control))
        .ok_or_else(|| {
            ApiError::Validation(format!(
                "name must be 1 to {MAX_NAME_CHARS} characters, without control characters"
            ))
        })
}

/// A return date is neither before the start nor after today in Paris.
fn check_return(started: Option<Day>, returned: Day, today: Day) -> Result<(), ApiError> {
    if started.is_some_and(|started| returned < started) {
        return Err(ApiError::Validation(
            "returned_on cannot be before started_on".into(),
        ));
    }
    if returned > today {
        return Err(ApiError::Validation(
            "returned_on cannot be after today".into(),
        ));
    }
    Ok(())
}

/// A Loan records something that has happened.
fn check_start(started: Option<Day>, today: Day) -> Result<(), ApiError> {
    if started.is_some_and(|started| started > today) {
        return Err(ApiError::Validation(
            "started_on cannot be after today".into(),
        ));
    }
    Ok(())
}

/// The refusal when a second Loan would be open on an item.
fn one_open(e: sqlx::Error) -> ApiError {
    on_constraint("loans_one_open", ApiError::LOAN_OPEN)(e)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewLoan {
    /// The User borrowing, on an owned item only. Exactly one of
    /// `borrower_id`, `lender_id` and `name`.
    #[schema(value_type = Option<Uuid>)]
    borrower_id: Option<UserId>,
    /// The User who lent you the book, on a borrowed item only.
    #[schema(value_type = Option<Uuid>)]
    lender_id: Option<UserId>,
    /// Someone outside the app: 1 to 100 characters, without control
    /// characters.
    name: Option<String>,
    /// `YYYY-MM-DD`, not after today in Paris. Leave out when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
}

/// Start a Loan on one of your Library Items.
///
/// An owned item is lent, to a User or a name. A borrowed one records who you
/// received it from: a name, or the User who owns the Edition, and then the Loan
/// is the one they would have recorded to you, on their item, linked to yours.
/// Another User's item is a 404.
#[utoipa::path(
    post,
    path = "/me/library/items/{id}/loans",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewLoan,
    responses(
        (status = 201, description = "The new, open Loan: yours, or with `lender_id` the one lent to you", body = PartyLoan),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The item is on the Wishlist (`loan_needs_ownership`); it already has an open Loan or is linked to one made to you, or the lender's copy is in one (`loan_open`); or the lender does not own the Edition (`lender_not_owner`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Not exactly one of `borrower_id`, `lender_id` and `name`; naming yourself, an unknown User or one without a display name; a `borrower_id` on a borrowed item or a `lender_id` on an owned one; a `lender_id` before you have a display name; a bad name or date, a `started_on` after today, or an unknown field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn start_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewLoan>,
) -> Result<(StatusCode, Json<PartyLoan>), ApiError> {
    let with = counterparty(input.borrower_id, input.name.as_deref())?;
    check_start(input.started_on, Day(state.clock.today_in_paris()))?;
    let started = input.started_on;
    let loan = match (with, input.lender_id) {
        (Some(with), None) => {
            PartyLoan::Lender(start_own(&state, user.id, item, with, started).await?)
        }
        (None, Some(lender)) => {
            PartyLoan::Borrower(start_received(&state, user.id, item, lender, started).await?)
        }
        _ => {
            return Err(ApiError::Validation(
                "give one of borrower_id, lender_id and name".into(),
            ));
        }
    };
    Ok((StatusCode::CREATED, Json(loan)))
}

/// A Loan on your own item.
async fn start_own(
    state: &AppState,
    user: UserId,
    item: LibraryItemId,
    with: Counterparty,
    started: Option<Day>,
) -> Result<OwnLoan, ApiError> {
    let id = LoanId::new();
    let mut tx = state.db.begin().await?;
    let (borrower, name) = with.into_parts();
    if let Some(borrower) = borrower {
        require_nameable(&mut tx, user, "borrower_id", borrower).await?;
    }
    // Locked, so the ownership cannot change under the new Loan.
    let ownership = lock_own_item(&mut tx, user, item).await?;
    let direction = LoanDirection::of(ownership).ok_or(ApiError::LOAN_NEEDS_OWNERSHIP)?;
    check_direction(direction, borrower.is_some())?;
    if open::on_item(&mut tx, item).await? {
        return Err(ApiError::LOAN_OPEN);
    }
    sqlx::query!(
        "INSERT INTO loans
             (id, library_item_id, user_id, direction, borrower_id, counterparty_name,
              started_on, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)",
        id.get(),
        item.get(),
        user.get(),
        direction as LoanDirection,
        borrower.map(UserId::get),
        name,
        started as Option<Day>,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(one_open)?;
    let loan = own_loan(&mut tx, user, id).await?;
    tx.commit().await?;
    Ok(loan)
}

/// The Loan `lender` made to you, recorded by you: on their item, linked to your
/// borrowed one.
async fn start_received(
    state: &AppState,
    user: UserId,
    item: LibraryItemId,
    lender: UserId,
    started: Option<Day>,
) -> Result<BorrowedLoan, ApiError> {
    let id = LoanId::new();
    let mut tx = state.db.begin().await?;
    // The Loan names both, so both are held, in id order.
    if lender.get() < user.get() {
        require_nameable(&mut tx, user, "lender_id", lender).await?;
    }
    if !hold_user(&mut tx, user).await? {
        return Err(ApiError::Validation(
            "pick a display name before naming a lender".into(),
        ));
    }
    if lender.get() >= user.get() {
        require_nameable(&mut tx, user, "lender_id", lender).await?;
    }
    let lent = sqlx::query_scalar!(
        "SELECT theirs.id FROM library_items mine
         JOIN library_items theirs ON theirs.edition_id = mine.edition_id
         WHERE mine.id = $1 AND mine.user_id = $2 AND theirs.user_id = $3",
        item.get(),
        user.get(),
        lender.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .map(LibraryItemId::from);
    let other = lent.map(|lent| (lender, lent));
    let (mine, lenders) = lock_items(&mut tx, (user, item), other).await?;
    match mine {
        Ownership::Borrowed => {}
        Ownership::Wishlist => return Err(ApiError::LOAN_NEEDS_OWNERSHIP),
        Ownership::Owned => {
            return Err(ApiError::Validation(
                "lender_id is only for a borrowed item".into(),
            ));
        }
    }
    let lent = lent
        .filter(|_| lenders == Some(Ownership::Owned))
        .ok_or(ApiError::LENDER_NOT_OWNER)?;
    if open::on_item(&mut tx, item).await? || open::on_item(&mut tx, lent).await? {
        return Err(ApiError::LOAN_OPEN);
    }
    sqlx::query!(
        "INSERT INTO loans
             (id, library_item_id, user_id, direction, borrower_id, borrower_item_id,
              started_on, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)",
        id.get(),
        lent.get(),
        lender.get(),
        LoanDirection::Lent as LoanDirection,
        user.get(),
        item.get(),
        started as Option<Day>,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(one_open)?;
    let loan = borrowed_loans(&mut tx, user, Some(id)).await?.pop();
    tx.commit().await?;
    loan.ok_or(ApiError::NotFound)
}

/// List the Loans of one of your Library Items.
///
/// The open one first, then by return date, latest first. Another User's item
/// is a 404.
#[utoipa::path(
    get,
    path = "/me/library/items/{id}/loans",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 200, description = "The item's Loans", body = Vec<OwnLoan>),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_item_loans(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
) -> Result<Json<Vec<OwnLoan>>, ApiError> {
    require_own_item(&state.db, user.id, item).await?;
    let mut db = state.db.acquire().await?;
    Ok(Json(own_loans(&mut db, user.id, Some(item), None).await?))
}

/// List the Loans of an item in any Library.
///
/// The open one first, then by return date, latest first. A borrowed item
/// linked to a Loan another User made to its owner shows that Loan too, as
/// `received` from them.
#[utoipa::path(
    get,
    path = "/libraries/{id}/items/{item_id}/loans",
    tag = "loans",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("item_id" = Uuid, Path, description = "Library Item id"),
    ),
    responses(
        (status = 200, description = "The item's Loans", body = Vec<ItemLoan>),
        (status = 404, description = "No such Library, or the item is not in it", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_library_item_loans(
    user: AuthUser,
    State(state): State<AppState>,
    Path((library, item)): Path<(LibraryId, LibraryItemId)>,
) -> Result<Json<Vec<ItemLoan>>, ApiError> {
    libraries::read_one(&state.db, user.id, library).await?;
    require_item_in(&state.db, library, item).await?;
    // The item's own Loans, and another User's linked to it: there the item is
    // the borrower's, so the other end is the lender.
    let rows = sqlx::query!(
        r#"SELECT l.id, l.library_item_id = $1 AS "own!",
                  l.user_id = $2 AS "is_own!",
                  l.direction AS "direction: LoanDirection", l.counterparty_name,
                  l.started_on AS "started_on: Day", l.returned_on AS "returned_on: Day",
                  u.id AS "user_id?", u.display_name::text AS display_name
           FROM loans l
           LEFT JOIN users u ON u.id =
               CASE WHEN l.library_item_id = $1 THEN l.borrower_id ELSE l.user_id END
           WHERE l.library_item_id = $1 OR l.borrower_item_id = $1
           ORDER BY l.returned_on DESC NULLS FIRST, l.created_at DESC, l.id DESC"#,
        item.get(),
        user.id.get(),
    )
    .fetch_all(&state.db)
    .await?;
    let loans = rows.into_iter().map(|r| ItemLoan {
        id: r.id,
        is_own: r.is_own,
        direction: if r.own {
            r.direction
        } else {
            LoanDirection::Received
        },
        user: r.user_id.map(|id| LoanUser {
            id,
            display_name: r.display_name,
        }),
        name: r.counterparty_name,
        started_on: r.started_on,
        returned_on: r.returned_on,
    });
    Ok(Json(loans.collect()))
}

/// List the Loans in which Users lent you a book.
///
/// Open ones first, then by return date, latest first.
#[utoipa::path(
    get,
    path = "/me/loans/borrowed",
    tag = "loans",
    responses(
        (status = 200, description = "The Loans naming you as borrower", body = Vec<BorrowedLoan>),
    )
)]
pub(crate) async fn list_borrowed_loans(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<BorrowedLoan>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(borrowed_loans(&mut db, user.id, None).await?))
}

/// List every Loan on your Library Items.
///
/// The open ones first, then by return date, latest first.
#[utoipa::path(
    get,
    path = "/me/loans",
    tag = "loans",
    responses(
        (status = 200, description = "Your Loans", body = Vec<OwnLoan>),
    )
)]
pub(crate) async fn list_own_loans(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<OwnLoan>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(own_loans(&mut db, user.id, None, None).await?))
}

/// A change to one of your Loans. Absent fields stay; `null` clears a date.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateLoan {
    /// The User borrowing, on a lent Loan only. Not nullable; not with `name`.
    #[serde(default)]
    #[schema(value_type = Option<Uuid>)]
    borrower_id: Patch<UserId>,
    /// Someone outside the app. Not nullable; not with `borrower_id`.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    name: Patch<String>,
    /// Not after today in Paris.
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Patch<Day>,
    /// Null reopens the Loan.
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Patch<Day>,
}

/// The start and return dates a change leaves the Loan with, if they fit.
fn changed_dates(
    started_on: Patch<Day>,
    returned_on: Patch<Day>,
    current: &Stored,
    today: Day,
) -> Result<(Option<Day>, Option<Day>), ApiError> {
    check_start(started_on.as_value().copied(), today)?;
    let given_return = returned_on.as_value().copied();
    let started = started_on.or(current.started_on);
    let returned = returned_on.or(current.returned_on);
    if let Some(given) = given_return {
        check_return(started, given, today)?;
    } else if let (Some(s), Some(r)) = (started, returned)
        && r < s
    {
        return Err(ApiError::Validation(
            "started_on cannot be after returned_on".into(),
        ));
    }
    Ok((started, returned))
}

/// Edit a Loan you lent or were lent.
///
/// Its direction and item never change. Either of its two Users corrects its
/// dates or reopens it, but only the lender says who it is with, and a Loan with
/// a typed name is its item owner's alone. Naming another counterparty unlinks
/// the borrower's item. So does a lender reopening a Loan whose linked item is no
/// longer borrowed or records another receipt; its borrower is refused instead.
/// To anyone else it is a 404.
#[utoipa::path(
    patch,
    path = "/me/loans/{id}",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    request_body = UpdateLoan,
    responses(
        (status = 200, description = "The updated Loan, as its lender or its borrower sees it", body = PartyLoan),
        (status = 404, description = "No such Loan of yours or to you", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Reopening it while its item, or your linked one, has another open Loan, or a received one while the item is linked to an open Loan made to you (`loan_open`), or when the ownership of either no longer matches it (`loan_needs_ownership`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A `borrower_id` or `name` from the borrower; both, or either null; naming yourself, an unknown User or one without a display name, or any User on a received Loan; a bad name or date, a `started_on` after today, or a return date before the start or after today", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
    Json(input): Json<UpdateLoan>,
) -> Result<Json<PartyLoan>, ApiError> {
    let borrower = input.borrower_id.required("borrower_id")?;
    let name = input.name.required("name")?;
    let with = counterparty(borrower, name.as_deref())?;
    let mut tx = state.db.begin().await?;
    // The User and the items are locked before the Loan, so read which first.
    let seen = sqlx::query!(
        "SELECT user_id, library_item_id, borrower_id, borrower_item_id FROM loans
         WHERE id = $1 AND (user_id = $2 OR borrower_id = $2)",
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let lender = UserId::from(seen.user_id);
    let by_borrower = lender != user.id;
    if by_borrower && with.is_some() {
        return Err(ApiError::Validation(
            "only the lender says who a Loan is with".into(),
        ));
    }
    let reopening = matches!(input.returned_on, Patch::Clear);
    let seen_borrower = seen.borrower_id.map(UserId::from);
    match &with {
        // Naming who is already named stays allowed out of the Circle.
        Some(Counterparty::User(borrower)) if seen_borrower == Some(*borrower) => {
            hold_user(&mut tx, *borrower).await?;
        }
        Some(Counterparty::User(borrower)) => {
            require_nameable(&mut tx, user.id, "borrower_id", *borrower).await?;
        }
        Some(Counterparty::Name(_)) => {}
        None => {
            if let Some(borrower) = seen_borrower {
                hold_user(&mut tx, borrower).await?;
            }
        }
    }
    // The borrower's linked item, if a reopen has to look at it: the Loan
    // stays with them, whether or not the request names them again.
    let linked = seen_borrower
        .filter(|borrower| match &with {
            Some(Counterparty::User(named)) => named == borrower,
            Some(Counterparty::Name(_)) => false,
            None => true,
        })
        .zip(seen.borrower_item_id.map(LibraryItemId::from))
        .filter(|_| reopening);
    let item = LibraryItemId::from(seen.library_item_id);
    let (ownership, _) = lock_items(&mut tx, (lender, item), linked).await?;
    let current = lock_loan(&mut tx, user.id, id).await?;

    let today = Day(state.clock.today_in_paris());
    let (started, returned) = changed_dates(input.started_on, input.returned_on, &current, today)?;
    let reopens = current.returned_on.is_some() && returned.is_none();
    if reopens && LoanDirection::of(ownership) != Some(current.direction) {
        return Err(ApiError::LOAN_NEEDS_OWNERSHIP);
    }
    // The Loan being reopened is still returned, so any open one is another.
    if reopens && open::on_item(&mut tx, item).await? {
        return Err(ApiError::LOAN_OPEN);
    }
    let mut next = current;
    if let Some(with) = with {
        next.name_counterparty(with);
    }
    check_direction(next.direction, next.borrower_id.is_some())?;
    if reopens
        && let (Some(borrower), Some(theirs)) = (next.borrower_id, next.borrower_item_id)
        && let Some(refusal) = why_unlink(&mut tx, borrower, theirs).await?
    {
        if by_borrower {
            return Err(refusal);
        }
        // Never refused: the lender is not told what the borrower did.
        next.borrower_item_id = None;
    }
    sqlx::query!(
        "UPDATE loans
         SET borrower_id = $2, counterparty_name = $3, borrower_item_id = $4,
             started_on = $5, returned_on = $6, updated_at = $7
         WHERE id = $1 AND (user_id = $8 OR borrower_id = $8)",
        id.get(),
        next.borrower_id.map(UserId::get),
        next.counterparty_name,
        next.borrower_item_id.map(LibraryItemId::get),
        started as Option<Day>,
        returned as Option<Day>,
        state.clock.now(),
        user.id.get(),
    )
    .execute(&mut *tx)
    .await
    .map_err(one_open)?;
    // Answered from the writer's transaction, then committed.
    let loan = as_party(&mut tx, user.id, lender, id).await?;
    tx.commit().await?;
    Ok(Json(loan))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReturnLoan {
    /// `YYYY-MM-DD`. Defaults to today in Europe/Paris.
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Option<Day>,
}

/// Mark a Loan returned.
///
/// Its lender or its borrower may; each gets their own shape back. To anyone
/// else it is a 404.
#[utoipa::path(
    post,
    path = "/me/loans/{id}/return",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    request_body = ReturnLoan,
    responses(
        (status = 200, description = "The returned Loan, as its lender or its borrower sees it", body = PartyLoan),
        (status = 404, description = "No such Loan of yours or to you", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already returned (`loan_returned`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, or one before the start or after today", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn return_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
    Json(input): Json<ReturnLoan>,
) -> Result<Json<PartyLoan>, ApiError> {
    let today = Day(state.clock.today_in_paris());
    let returned = input.returned_on.unwrap_or(today);
    let mut tx = state.db.begin().await?;
    // Either party's: the lender by `user_id`, the borrower by `borrower_id`.
    let current = sqlx::query!(
        r#"SELECT user_id, started_on AS "started_on: Day", returned_on AS "returned_on: Day"
           FROM loans WHERE id = $1 AND (user_id = $2 OR borrower_id = $2)
           FOR UPDATE"#,
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    if current.returned_on.is_some() {
        return Err(ApiError::LOAN_RETURNED);
    }
    check_return(current.started_on, returned, today)?;
    sqlx::query!(
        "UPDATE loans SET returned_on = $2, updated_at = $3
         WHERE id = $1 AND (user_id = $4 OR borrower_id = $4)",
        id.get(),
        returned as Day,
        state.clock.now(),
        user.id.get(),
    )
    .execute(&mut *tx)
    .await?;
    let loan = as_party(&mut tx, user.id, current.user_id.into(), id).await?;
    tx.commit().await?;
    Ok(Json(loan))
}

/// Remove a Loan you lent or were lent.
///
/// For one recorded by mistake: it goes for both Users, and the borrower's item
/// stays borrowed. To anyone else it is a 404.
#[utoipa::path(
    delete,
    path = "/me/loans/{id}",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    responses(
        (status = 204, description = "The Loan is removed"),
        (status = 404, description = "No such Loan of yours or to you", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM loans WHERE id = $1 AND (user_id = $2 OR borrower_id = $2)",
        id.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Add the Edition lent to you to your Library, as borrowed.
///
/// Links the item to the Loan, open or returned: a new item, your Wishlist one
/// turned borrowed with all it holds, or the one you already borrow. Asking
/// again answers with the linked item. Only the borrower may: to anyone else,
/// the lender included, it is a 404.
#[utoipa::path(
    post,
    path = "/me/loans/{id}/borrowed-item",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    responses(
        (status = 201, description = "The new borrowed Library Item", body = OwnLibraryItem),
        (status = 200, description = "Your Library Item, now linked or already so", body = OwnLibraryItem),
        (status = 404, description = "No such Loan to you", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "You own the Edition (`already_owned`), or the Loan is open and your borrowed item is already in another open one (`loan_open`)", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn add_borrowed_item(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
) -> Result<(StatusCode, Json<OwnLibraryItem>), ApiError> {
    // The item is locked before the Loan, so read which Edition first.
    let seen = sqlx::query!(
        "SELECT i.edition_id, l.borrower_item_id
         FROM loans l JOIN library_items i ON i.id = l.library_item_id
         WHERE l.id = $1 AND l.borrower_id = $2",
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    if let Some(linked) = seen.borrower_item_id {
        return already_linked(&state, user.id, linked.into()).await;
    }
    let edition = EditionId::from(seen.edition_id);
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    // Held first, as the lock order asks: the Loan names them.
    hold_user(&mut tx, user.id).await?;
    let (item, created) = items::borrow(&mut tx, user.id, edition, now).await?;
    let current = sqlx::query!(
        r#"SELECT borrower_item_id, returned_on IS NULL AS "open!" FROM loans
           WHERE id = $1 AND borrower_id = $2
           FOR UPDATE"#,
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    // Linked meanwhile: dropping the transaction undoes what was done here.
    if let Some(linked) = current.borrower_item_id {
        drop(tx);
        return already_linked(&state, user.id, linked.into()).await;
    }
    // A returned Loan is history: it links whatever the item is in now.
    if current.open && open::on_item(&mut tx, item).await? {
        return Err(ApiError::LOAN_OPEN);
    }
    sqlx::query!(
        "UPDATE loans SET borrower_item_id = $2, updated_at = $3
         WHERE id = $1 AND borrower_id = $4",
        id.get(),
        item.get(),
        now,
        user.id.get(),
    )
    .execute(&mut *tx)
    .await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let item = items::own_item(&mut tx, user.id, item).await?;
    tx.commit().await?;
    Ok((status, Json(item)))
}

async fn already_linked(
    state: &AppState,
    user: UserId,
    item: LibraryItemId,
) -> Result<(StatusCode, Json<OwnLibraryItem>), ApiError> {
    Ok((
        StatusCode::OK,
        Json(items::own_item(&mut *state.db.acquire().await?, user, item).await?),
    ))
}
