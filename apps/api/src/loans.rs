//! Loans: a book passing between two people, lent from an owned Library Item or
//! received on a borrowed one. The other person is a typed name, shown to no
//! one but the item's owner. An item keeps its past Loans and has at most one
//! open.
//!
//! Every query names the owner, so another User's item or Loan gives the same
//! 404 as a missing one. Lock order: the item's row, then its Loans'.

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
    ids::{LibraryItemId, LoanId, UserId},
    items::{Ownership, lock_own_item, require_own_item},
    state::AppState,
    text,
    users::UserName,
};

const MAX_NAME_CHARS: usize = 100;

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
    /// The name you typed for someone outside the app. Only ever returned to
    /// you.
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

/// `user`'s Loans, of one item or one Loan if asked: the open ones first, then
/// by return date, latest first.
async fn own_loans(
    db: &sqlx::PgPool,
    user: UserId,
    item: Option<LibraryItemId>,
    loan: Option<LoanId>,
) -> Result<Vec<OwnLoan>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT l.id, l.library_item_id, i.edition_id,
                  l.direction AS "direction: LoanDirection", l.counterparty_name,
                  l.started_on AS "started_on: Day", l.returned_on AS "returned_on: Day",
                  l.created_at
           FROM loans l JOIN library_items i ON i.id = l.library_item_id
           WHERE l.user_id = $1
             AND ($2::uuid IS NULL OR l.library_item_id = $2)
             AND ($3::uuid IS NULL OR l.id = $3)
           ORDER BY l.returned_on DESC NULLS FIRST, l.created_at DESC, l.id DESC"#,
        user.get(),
        item.map(LibraryItemId::get),
        loan.map(LoanId::get),
    )
    .fetch_all(db)
    .await?;
    let edition_ids: Vec<_> = rows.iter().map(|r| r.edition_id).collect();
    let editions = editions::by_ids(db, &edition_ids).await?;
    rows.into_iter()
        .map(|r| {
            // Two Loans of one item share its Edition.
            let edition = editions
                .get(&r.edition_id)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("item refers to a missing Edition"))?;
            Ok(OwnLoan {
                id: r.id,
                library_item_id: r.library_item_id,
                edition,
                direction: r.direction,
                borrower: None,
                name: r.counterparty_name,
                started_on: r.started_on,
                returned_on: r.returned_on,
                created_at: r.created_at,
            })
        })
        .collect()
}

async fn own_loan(db: &sqlx::PgPool, user: UserId, loan: LoanId) -> Result<OwnLoan, ApiError> {
    own_loans(db, user, None, Some(loan))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

/// What a Loan holds that a change to it depends on.
struct Stored {
    direction: LoanDirection,
    counterparty_name: Option<String>,
    started_on: Option<Day>,
    returned_on: Option<Day>,
}

/// `user`'s Loan, locked until the transaction ends.
async fn lock_loan(db: &mut PgConnection, user: UserId, loan: LoanId) -> Result<Stored, ApiError> {
    sqlx::query_as!(
        Stored,
        r#"SELECT direction AS "direction: LoanDirection", counterparty_name,
                  started_on AS "started_on: Day", returned_on AS "returned_on: Day"
           FROM loans WHERE id = $1 AND user_id = $2
           FOR UPDATE"#,
        loan.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)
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

/// The refusal when a second Loan would be open on an item.
fn one_open(e: sqlx::Error) -> ApiError {
    on_constraint("loans_one_open", ApiError::LoanOpen)(e)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewLoan {
    /// Someone outside the app: 1 to 100 characters, without control
    /// characters.
    name: String,
    /// `YYYY-MM-DD`. Leave out when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
}

/// Start a Loan on one of your Library Items.
///
/// An owned item is lent; a borrowed one records who you received it from.
/// Another User's item is a 404.
#[utoipa::path(
    post,
    path = "/me/library/items/{id}/loans",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewLoan,
    responses(
        (status = 201, description = "The new, open Loan", body = OwnLoan),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The item is on the Wishlist (`loan_needs_ownership`) or already has an open Loan (`loan_open`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad name or date, or an unknown field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn start_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewLoan>,
) -> Result<(StatusCode, Json<OwnLoan>), ApiError> {
    let name = typed_name(&input.name)?;
    let id = LoanId::new();
    let mut tx = state.db.begin().await?;
    // Locked, so the ownership cannot change under the new Loan.
    let ownership = lock_own_item(&mut tx, user.id, item).await?;
    let direction = LoanDirection::of(ownership).ok_or(ApiError::LoanNeedsOwnership)?;
    sqlx::query!(
        "INSERT INTO loans
             (id, library_item_id, user_id, direction, counterparty_name, started_on,
              created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        id.get(),
        item.get(),
        user.id.get(),
        direction as LoanDirection,
        name,
        input.started_on as Option<Day>,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(one_open)?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(own_loan(&state.db, user.id, id).await?),
    ))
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
    Ok(Json(own_loans(&state.db, user.id, Some(item), None).await?))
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
    Ok(Json(own_loans(&state.db, user.id, None, None).await?))
}

/// A change to one of your Loans. Absent fields stay; `null` clears a date.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateLoan {
    /// Someone outside the app. Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    name: Patch<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Patch<Day>,
    /// Null reopens the Loan.
    #[serde(default)]
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Patch<Day>,
}

/// Edit one of your Loans.
///
/// Its direction and item never change. Another User's Loan is a 404.
#[utoipa::path(
    patch,
    path = "/me/loans/{id}",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    request_body = UpdateLoan,
    responses(
        (status = 200, description = "The updated Loan", body = OwnLoan),
        (status = 404, description = "No such Loan of yours", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Reopening it while the item has another open Loan (`loan_open`), or when the item's ownership no longer matches it (`loan_needs_ownership`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad name or date, `name` null, or a return date before the start or after today", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
    Json(input): Json<UpdateLoan>,
) -> Result<Json<OwnLoan>, ApiError> {
    let name = input.name.required("name")?;
    let name = name.as_deref().map(typed_name).transpose()?;
    let mut tx = state.db.begin().await?;
    // The item's row is locked before the Loan's, so read which item first.
    let item = sqlx::query_scalar!(
        "SELECT library_item_id FROM loans WHERE id = $1 AND user_id = $2",
        id.get(),
        user.id.get(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let ownership = lock_own_item(&mut tx, user.id, LibraryItemId::from(item)).await?;
    let current = lock_loan(&mut tx, user.id, id).await?;

    let given_return = input.returned_on.as_value().copied();
    let started = input.started_on.or(current.started_on);
    let returned = input.returned_on.or(current.returned_on);
    if let Some(given) = given_return {
        check_return(started, given, Day(state.clock.today_in_paris()))?;
    } else if let (Some(s), Some(r)) = (started, returned)
        && r < s
    {
        return Err(ApiError::Validation(
            "started_on cannot be after returned_on".into(),
        ));
    }
    let reopens = current.returned_on.is_some() && returned.is_none();
    if reopens && LoanDirection::of(ownership) != Some(current.direction) {
        return Err(ApiError::LoanNeedsOwnership);
    }
    sqlx::query!(
        "UPDATE loans
         SET counterparty_name = $2, started_on = $3, returned_on = $4, updated_at = $5
         WHERE id = $1",
        id.get(),
        name.or(current.counterparty_name),
        started as Option<Day>,
        returned as Option<Day>,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(one_open)?;
    tx.commit().await?;
    Ok(Json(own_loan(&state.db, user.id, id).await?))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReturnLoan {
    /// `YYYY-MM-DD`. Defaults to today in Europe/Paris.
    #[schema(value_type = Option<String>, format = Date)]
    returned_on: Option<Day>,
}

/// Mark one of your Loans returned.
///
/// Another User's Loan is a 404.
#[utoipa::path(
    post,
    path = "/me/loans/{id}/return",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    request_body = ReturnLoan,
    responses(
        (status = 200, description = "The returned Loan", body = OwnLoan),
        (status = 404, description = "No such Loan of yours", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Already returned (`loan_returned`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Bad date, or one before the start or after today", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn return_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
    Json(input): Json<ReturnLoan>,
) -> Result<Json<OwnLoan>, ApiError> {
    let today = Day(state.clock.today_in_paris());
    let returned = input.returned_on.unwrap_or(today);
    let mut tx = state.db.begin().await?;
    let current = lock_loan(&mut tx, user.id, id).await?;
    if current.returned_on.is_some() {
        return Err(ApiError::LoanReturned);
    }
    check_return(current.started_on, returned, today)?;
    sqlx::query!(
        "UPDATE loans SET returned_on = $2, updated_at = $3 WHERE id = $1",
        id.get(),
        returned as Day,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(own_loan(&state.db, user.id, id).await?))
}

/// Remove one of your Loans.
///
/// For one recorded by mistake. Another User's Loan is a 404.
#[utoipa::path(
    delete,
    path = "/me/loans/{id}",
    tag = "loans",
    params(("id" = Uuid, Path, description = "Loan id")),
    responses(
        (status = 204, description = "The Loan is removed"),
        (status = 404, description = "No such Loan of yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete_loan(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LoanId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM loans WHERE id = $1 AND user_id = $2",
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
