//! Stats, Reading goals, Streak and Badges. Only the Reading goal is stored:
//! everything else is computed on demand from the owner's history. Nothing
//! depends on this module.

mod badges;
pub(crate) mod goals;
mod library;

use sqlx::PgPool;

use crate::{
    error::ApiError,
    ids::{LibraryId, UserId},
    libraries,
};

/// Whose history is asked for, and whether they are the one asking.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code, reason = "read by the stats and badges routes")]
struct Subject {
    owner: UserId,
    viewer_is_owner: bool,
}

#[allow(dead_code, reason = "used by the stats and badges routes")]
impl Subject {
    fn own(user: UserId) -> Self {
        Self {
            owner: user,
            viewer_is_owner: true,
        }
    }

    /// The owner of a Library `viewer` may read; the usual 404 otherwise.
    async fn of_library(db: &PgPool, viewer: UserId, id: LibraryId) -> Result<Self, ApiError> {
        let (_, readable) = libraries::read_one(db, viewer, id).await?;
        let owner = sqlx::query_scalar!(
            "SELECT user_id FROM libraries WHERE id = $1",
            readable.id().get(),
        )
        .fetch_one(db)
        .await?;
        let owner = UserId::from(owner);
        Ok(Self {
            owner,
            viewer_is_owner: owner == viewer,
        })
    }
}
