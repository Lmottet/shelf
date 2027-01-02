//! What a change makes of a Loan. No database: [`super::update_loan`] locks and
//! reads the facts, and these functions decide.

use crate::{
    day::Day,
    error::ApiError,
    extract::Patch,
    ids::{LibraryItemId, UserId},
    items::Ownership,
};

use super::{Counterparty, LoanDirection, check_direction, check_return, check_start};

/// What a Loan holds that a change to it depends on, and that a change writes.
#[derive(Debug, Clone)]
pub(super) struct Stored {
    pub(super) direction: LoanDirection,
    pub(super) borrower_id: Option<UserId>,
    pub(super) borrower_item_id: Option<LibraryItemId>,
    pub(super) counterparty_name: Option<String>,
    pub(super) started_on: Option<Day>,
    pub(super) returned_on: Option<Day>,
}

impl Stored {
    /// Whether this `returned_on` opens a returned Loan again.
    pub(super) fn reopened_by(&self, returned_on: &Patch<Day>) -> bool {
        self.returned_on.is_some() && matches!(returned_on, Patch::Clear)
    }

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

    /// The linked item cannot stay with the reopened Loan, for `why`. Its
    /// borrower is told. Its lender is never refused, nor told what the
    /// borrower did: the link goes.
    pub(super) fn unlink(&mut self, why: ApiError, by_borrower: bool) -> Result<(), ApiError> {
        if by_borrower {
            return Err(why);
        }
        self.borrower_item_id = None;
        Ok(())
    }
}

/// The request, once read.
pub(super) struct Asked {
    pub(super) with: Option<Counterparty>,
    pub(super) started_on: Patch<Day>,
    pub(super) returned_on: Patch<Day>,
}

/// The item the Loan is on.
#[derive(Clone, Copy)]
pub(super) struct Item {
    pub(super) ownership: Ownership,
    /// Only looked at for a reopen, where the Loan itself is still returned.
    pub(super) has_open_loan: bool,
}

/// The Loan as `asked` leaves it, if it may be left that way. A linked item a
/// reopen keeps is still to be looked at: see [`Stored::unlink`].
pub(super) fn apply(
    current: Stored,
    asked: Asked,
    item: Item,
    today: Day,
) -> Result<Stored, ApiError> {
    let reopens = current.reopened_by(&asked.returned_on);
    let (started_on, returned_on) =
        changed_dates(asked.started_on, asked.returned_on, &current, today)?;
    if reopens && LoanDirection::of(item.ownership) != Some(current.direction) {
        return Err(ApiError::LOAN_NEEDS_OWNERSHIP);
    }
    if reopens && item.has_open_loan {
        return Err(ApiError::LOAN_OPEN);
    }
    let mut next = Stored {
        started_on,
        returned_on,
        ..current
    };
    if let Some(with) = asked.with {
        next.name_counterparty(with);
    }
    check_direction(next.direction, next.borrower_id.is_some())?;
    Ok(next)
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

#[cfg(test)]
mod tests {
    use time::macros::date;
    use uuid::Uuid;

    use super::*;

    const TODAY: Day = Day(date!(2026 - 03 - 10));
    const FIRST: Day = Day(date!(2026 - 03 - 01));
    const FIFTH: Day = Day(date!(2026 - 03 - 05));

    fn user(n: u128) -> UserId {
        UserId::from(Uuid::from_u128(n))
    }

    fn linked() -> LibraryItemId {
        LibraryItemId::from(Uuid::from_u128(9))
    }

    /// Lent to User 1, whose item is linked, from the 1st to the 5th.
    fn returned() -> Stored {
        Stored {
            direction: LoanDirection::Lent,
            borrower_id: Some(user(1)),
            borrower_item_id: Some(linked()),
            counterparty_name: None,
            started_on: Some(FIRST),
            returned_on: Some(FIFTH),
        }
    }

    fn asked(with: Option<Counterparty>, returned_on: Patch<Day>) -> Asked {
        Asked {
            with,
            started_on: Patch::Keep,
            returned_on,
        }
    }

    const AT_HOME: Item = Item {
        ownership: Ownership::Owned,
        has_open_loan: false,
    };

    fn code(result: Result<Stored, ApiError>) -> String {
        format!("{:?}", result.map(|_| ()))
    }

    fn refusal(e: ApiError) -> String {
        format!("{:?}", Err::<(), _>(e))
    }

    #[test]
    fn a_reopen_needs_the_ownership_and_the_item_free() {
        for (ownership, has_open_loan, why) in [
            (Ownership::Borrowed, false, ApiError::LOAN_NEEDS_OWNERSHIP),
            // Ownership is said before the open Loan.
            (Ownership::Wishlist, true, ApiError::LOAN_NEEDS_OWNERSHIP),
            (Ownership::Owned, true, ApiError::LOAN_OPEN),
        ] {
            let item = Item {
                ownership,
                has_open_loan,
            };
            let got = apply(returned(), asked(None, Patch::Clear), item, TODAY);
            assert_eq!(code(got), refusal(why));
        }
        let next = apply(returned(), asked(None, Patch::Clear), AT_HOME, TODAY).unwrap();
        assert_eq!(next.returned_on, None);
        assert_eq!(next.borrower_item_id, Some(linked()));
    }

    #[test]
    fn what_is_not_reopened_does_not_depend_on_the_item() {
        let elsewhere = Item {
            ownership: Ownership::Wishlist,
            has_open_loan: true,
        };
        let open = Stored {
            returned_on: None,
            ..returned()
        };
        assert!(apply(open, asked(None, Patch::Clear), elsewhere, TODAY).is_ok());
        assert!(apply(returned(), asked(None, Patch::Keep), elsewhere, TODAY).is_ok());
    }

    #[test]
    fn a_linked_item_stays_only_with_the_same_borrower() {
        for (with, item, name) in [
            (Counterparty::User(user(1)), Some(linked()), None),
            (Counterparty::User(user(2)), None, None),
            (Counterparty::Name("Jo".into()), None, Some("Jo")),
        ] {
            let next = apply(returned(), asked(Some(with), Patch::Keep), AT_HOME, TODAY).unwrap();
            assert_eq!(next.borrower_item_id, item);
            assert_eq!(next.counterparty_name.as_deref(), name);
        }
    }

    #[test]
    fn dates_must_fit_what_the_loan_already_holds() {
        let late = Asked {
            with: None,
            started_on: Patch::Set(TODAY),
            returned_on: Patch::Keep,
        };
        assert!(apply(returned(), late, AT_HOME, TODAY).is_err());
        let early = asked(None, Patch::Set(Day(date!(2026 - 02 - 01))));
        assert!(apply(returned(), early, AT_HOME, TODAY).is_err());
    }

    #[test]
    fn only_the_borrower_is_told_why_the_link_cannot_stay() {
        let mut next = returned();
        let told = next.unlink(ApiError::LOAN_OPEN, true);
        assert_eq!(format!("{told:?}"), refusal(ApiError::LOAN_OPEN));
        assert_eq!(next.borrower_item_id, Some(linked()));
        next.unlink(ApiError::LOAN_OPEN, false).unwrap();
        assert_eq!(next.borrower_item_id, None);
    }
}
