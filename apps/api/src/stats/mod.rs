//! Stats, Reading goals, Streak and Badges. Only the Reading goal is stored:
//! everything else is computed on demand from the owner's history. Nothing
//! depends on this module.

pub(crate) mod badges;
pub(crate) mod goals;
pub(crate) mod library;
mod loans_given;
mod pages;
mod streak;

use sqlx::PgPool;

use crate::{
    error::ApiError,
    ids::{LibraryId, UserId},
    libraries,
};

/// The calendar year asked for, if it is one a goal or stats can have. It is
/// read wider than `i32` so that a huge one is refused here too.
fn check_year(year: i64) -> Result<i32, ApiError> {
    i32::try_from(year)
        .ok()
        .filter(|year| (1..=9999).contains(year))
        .ok_or_else(|| ApiError::Validation("year must be between 1 and 9999".into()))
}

/// Whose history is asked for, and whether they are the one asking.
#[derive(Debug, Clone, Copy)]
struct Subject {
    owner: UserId,
    viewer_is_owner: bool,
}

impl Subject {
    fn own(user: UserId) -> Self {
        Self {
            owner: user,
            viewer_is_owner: true,
        }
    }

    /// The owner of a Library `viewer` may read; the usual 404 otherwise.
    async fn of_library(db: &PgPool, viewer: UserId, id: LibraryId) -> Result<Self, ApiError> {
        let (library, _) = libraries::read_one(db, viewer, id).await?;
        let owner = library.owner_id();
        Ok(Self {
            owner,
            viewer_is_owner: owner == viewer,
        })
    }
}
