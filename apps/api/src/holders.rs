//! "Who owns this?": the caller's own Library Item for an Edition and the
//! Users who own it.
//!
//! It only composes what other modules let the caller see: `editions` decides
//! which Editions are theirs to ask about or be shown, `series` which are the
//! same tome, `libraries` which Libraries are theirs to read, and `items` reads
//! inside those. Nothing depends on this module.

use std::collections::HashMap;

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
    series::memberships,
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

/// Another User who owns the Edition, in a Library you may see.
#[derive(Serialize, ToSchema)]
pub(crate) struct EditionOwner {
    user: libraries::Owner,
    /// Their Library, to open it at this Library Item.
    library_id: Uuid,
    item_id: Uuid,
    /// Whether a lent Loan is open on their Library Item.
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
    /// The other Editions at the same position in one of this Edition's Series,
    /// each once, held or not. By publication year (unknown last), then title.
    same_tome: Vec<SameTomeEdition>,
}

/// Split what is held of one Edition into the viewer's own item and the other
/// owners, keeping their order.
fn split(held: Vec<Holding>, viewer: UserId) -> (Option<HeldItem>, Vec<EditionOwner>) {
    let mut mine = None;
    let mut owners = Vec::new();
    for h in held {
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
/// Your own item for it, whatever its ownership, and the other Users who own it
/// in a visible Library, each with whether their item is lent out.
/// Borrowed items, Wishlists and private Libraries never appear among the
/// owners. The same tome lists the other Editions at exactly the same position
/// in a Series, each with your item and its owners under the same rules. Your
/// own manual Edition answers your item only.
#[utoipa::path(
    get,
    operation_id = "get_edition_holders",
    path = "/editions/{id}/holders",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "Your item and the other owners, for this Edition and the others of the same tome", body = EditionHolders),
        (status = 404, description = "No such Edition, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<EditionHolders>, ApiError> {
    // Nobody else can hold a manual Edition: only your own item is read.
    let (libraries, same_tome) = if editions::visible(&state.db, user.id, id).await?.is_manual {
        (Vec::new(), Vec::new())
    } else {
        let others = memberships::sharing_a_place(&state.db, id).await?;
        (
            libraries::readable_directory(&state.db, user.id).await?,
            editions::visible_in_order(&state.db, user.id, &others).await?,
        )
    };
    let ids: Vec<Uuid> = std::iter::once(id.get())
        .chain(same_tome.iter().copied())
        .collect();
    let mut held: HashMap<Uuid, Vec<Holding>> = HashMap::new();
    for h in items::holdings(&state.db, user.id, &libraries, &ids).await? {
        held.entry(h.edition_id).or_default().push(h);
    }
    let mut held_of = |edition: Uuid| split(held.remove(&edition).unwrap_or_default(), user.id);

    let (mine, owners) = held_of(id.get());
    let mut editions = if same_tome.is_empty() {
        HashMap::new()
    } else {
        editions::by_ids(&mut *state.db.acquire().await?, &same_tome).await?
    };
    let same_tome = same_tome
        .into_iter()
        .filter_map(|other| {
            let edition = editions.remove(&other)?;
            let (mine, owners) = held_of(other);
            Some(SameTomeEdition {
                edition,
                mine,
                owners,
            })
        })
        .collect();
    Ok(Json(EditionHolders {
        mine,
        owners,
        same_tome,
    }))
}
