//! "Who owns this?": the caller's own Library Item for an Edition and the
//! Users who own a copy of it.
//!
//! It only composes what other modules let the caller see: `editions` decides
//! whether the Edition is theirs to ask about, `libraries` which Libraries are,
//! and `items` reads inside those. Nothing depends on this module.

use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::{self, Edition},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{EditionId, UserId},
    items::{self, Holding, Ownership},
    libraries,
    state::AppState,
};

/// Your own Library Item for an Edition.
#[derive(Serialize, ToSchema)]
pub(crate) struct HeldItem {
    item_id: Uuid,
    ownership: Ownership,
    /// Whether a lent Loan is open on it.
    lent: bool,
}

/// Another User who owns a copy, in a Library you may see.
#[derive(Serialize, ToSchema)]
pub(crate) struct EditionOwner {
    user: libraries::Owner,
    /// Their Library, to open it at this book.
    library_id: Uuid,
    item_id: Uuid,
    /// Whether a lent Loan is open on their copy.
    lent: bool,
}

/// Another Edition of the same tome, with who holds it.
#[derive(Serialize, ToSchema)]
pub(crate) struct SameTomeEdition {
    edition: Edition,
    mine: Option<HeldItem>,
    owners: Vec<EditionOwner>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct EditionHolders {
    /// Null when your Library has no item for this Edition.
    mine: Option<HeldItem>,
    /// By display name, those without one last.
    owners: Vec<EditionOwner>,
    /// Always empty for now.
    same_tome: Vec<SameTomeEdition>,
}

/// Split what is held of `edition` into the viewer's own item and the other
/// owners, keeping their order.
fn of_edition(
    held: Vec<Holding>,
    edition: EditionId,
    viewer: UserId,
) -> (Option<HeldItem>, Vec<EditionOwner>) {
    let mut mine = None;
    let mut owners = Vec::new();
    for h in held.into_iter().filter(|h| h.edition_id == edition.get()) {
        if h.owner.id() == viewer {
            mine = Some(HeldItem {
                item_id: h.item_id,
                ownership: h.ownership,
                lent: h.lent,
            });
        } else if h.ownership == Ownership::Owned {
            owners.push(EditionOwner {
                user: h.owner,
                library_id: h.library_id,
                item_id: h.item_id,
                lent: h.lent,
            });
        }
    }
    (mine, owners)
}

/// Who owns this Edition?
///
/// Your own item for it, whatever its ownership, and the other Users who own a
/// copy in a visible Library, each with whether that copy is lent out.
/// Borrowed items, Wishlists and private Libraries never appear among the
/// owners. Your own manual Edition answers your item only.
#[utoipa::path(
    get,
    operation_id = "get_edition_holders",
    path = "/editions/{id}/holders",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "Your item and the other owners", body = EditionHolders),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<EditionHolders>, ApiError> {
    // Nobody else can hold a manual Edition: only your own item is read.
    let libraries = if editions::visible(&state.db, user.id, id).await?.is_manual {
        Vec::new()
    } else {
        libraries::readable_directory(&state.db, user.id).await?
    };
    let held = items::holdings(&state.db, user.id, &libraries, &[id.get()]).await?;
    let (mine, owners) = of_edition(held, id, user.id);
    Ok(Json(EditionHolders {
        mine,
        owners,
        same_tome: Vec::new(),
    }))
}
