//! The Badges routes: Streak and Badges.

use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;

use super::{
    Subject,
    streak::{self, Streak},
};
use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::LibraryId,
    state::AppState,
};

/// What a Library's owner has achieved by reading, over their whole history.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryBadges {
    streak: Streak,
}

async fn badges_of(state: &AppState, subject: Subject) -> Result<Json<LibraryBadges>, ApiError> {
    let today = state.clock.today_in_paris();
    let days = streak::activity_days(&state.db, subject.owner, today).await?;
    Ok(Json(LibraryBadges {
        streak: streak::streak(&days, today),
    }))
}

/// Get your Streak and Badges.
///
/// The Streak counts consecutive days, in the Europe/Paris calendar, on which
/// you logged progress, started a Reading or finished one.
#[utoipa::path(
    get,
    operation_id = "get_own_library_badges",
    path = "/me/library/badges",
    tag = "stats",
    responses(
        (status = 200, description = "Your Streak and Badges", body = LibraryBadges),
    )
)]
pub(crate) async fn get_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<LibraryBadges>, ApiError> {
    badges_of(&state, Subject::own(user.id)).await
}

/// Get the Streak and Badges of a Library.
///
/// Open to everyone who may view the Library. Another User's private Library,
/// for Admins too, answers 404 exactly like a Library that does not exist.
#[utoipa::path(
    get,
    operation_id = "get_library_badges",
    path = "/libraries/{id}/badges",
    tag = "stats",
    params(("id" = Uuid, Path, description = "Library id")),
    responses(
        (status = 200, description = "The owner's Streak and Badges", body = LibraryBadges),
        (status = 404, description = "No such Library, or it is private and not yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_of_library(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
) -> Result<Json<LibraryBadges>, ApiError> {
    let subject = Subject::of_library(&state.db, user.id, id).await?;
    badges_of(&state, subject).await
}
