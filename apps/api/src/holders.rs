//! "Who owns this?": for one Edition, the caller's own Library Item and the
//! Users who own it; for typed text, the owned Editions it finds.
//!
//! It only composes other modules' reads: `editions` finds and orders
//! Editions, `series` says which are the same tome, and `items` who holds
//! them. Nothing depends on this module.

use std::collections::HashMap;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::{self, Edition},
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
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

/// A User who owns the Edition.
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

impl From<Holding> for EditionOwner {
    fn from(held: Holding) -> Self {
        Self {
            user: held.owner,
            library_id: held.library_id,
            item_id: held.item_id,
            lent: held.lent,
        }
    }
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
            owners.push(h.into());
        }
    }
    (mine, owners)
}

/// Who owns this Edition?
///
/// Your own item for it, whatever its ownership, and the other Users who own it
/// in their Library, each with whether their item is lent out.
/// Borrowed items and Wishlists never appear among the owners. The same tome lists the other Editions at exactly the same position
/// in a Series, each with your item and its owners under the same rules.
#[utoipa::path(
    get,
    operation_id = "get_edition_holders",
    path = "/editions/{id}/holders",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "Your item and the other owners, for this Edition and the others of the same tome", body = EditionHolders),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<EditionHolders>, ApiError> {
    editions::require(&state.db, id).await?;
    let others = memberships::sharing_a_place(&state.db, id).await?;
    let same_tome = editions::in_order(&state.db, &others).await?;
    let ids: Vec<Uuid> = std::iter::once(id.get())
        .chain(same_tome.iter().copied())
        .collect();
    let mut held: HashMap<Uuid, Vec<Holding>> = HashMap::new();
    for h in items::holdings(&state.db, &ids).await? {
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

/// The most Editions a search answers with.
const MOST_FOUND: usize = 50;

#[derive(Deserialize)]
pub(crate) struct Search {
    q: String,
}

/// An Edition someone owns.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnedEdition {
    edition: Edition,
    /// Everyone who owns it, you included. By display name, those without one
    /// last.
    owners: Vec<EditionOwner>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct OwnedEditions {
    /// By title, ignoring case and accents.
    editions: Vec<OwnedEdition>,
    /// Whether more owned Editions match than are listed.
    more: bool,
}

/// Search the Editions someone owns.
///
/// The Editions the text finds that at least one User owns, each with its
/// owners, you included. An ISBN-10 or ISBN-13 finds that Edition; other text
/// finds those whose title and Author names hold every word, ignoring case and
/// accents. Borrowed items and Wishlists neither list an Edition nor appear among
/// its owners. At most 50 Editions; blank text finds none.
#[utoipa::path(
    get,
    operation_id = "search_owned_editions",
    path = "/editions/owned",
    tag = "editions",
    params(("q" = String, Query, description = "Title, Author or ISBN")),
    responses(
        (status = 200, description = "The owned Editions found, and whether there are more", body = OwnedEditions),
    )
)]
pub(crate) async fn search(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(Search { q }): Query<Search>,
) -> Result<Json<OwnedEditions>, ApiError> {
    let found = editions::search(&state.db, &q).await?;
    let mut owned: HashMap<Uuid, Vec<EditionOwner>> = HashMap::new();
    for h in items::holdings(&state.db, &found).await? {
        if h.ownership == Ownership::Owned {
            owned.entry(h.edition_id).or_default().push(h.into());
        }
    }
    let more = owned.len() > MOST_FOUND;
    let ids: Vec<Uuid> = owned.keys().copied().collect();
    let ids = editions::by_title(&state.db, &ids, MOST_FOUND).await?;
    let mut editions = editions::by_ids(&mut *state.db.acquire().await?, &ids).await?;
    let listed = ids
        .iter()
        .filter_map(|id| {
            Some(OwnedEdition {
                edition: editions.remove(id)?,
                owners: owned.remove(id)?,
            })
        })
        .collect();
    Ok(Json(OwnedEditions {
        editions: listed,
        more,
    }))
}
