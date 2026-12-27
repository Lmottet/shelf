//! "Who owns this?": for one Edition, the caller's own Library Item, the Users
//! who own it and those who have it as borrowed or on their Wishlist; for typed
//! text, the owned Editions it finds ([`owned`], which the web and the bot's
//! `/owns` share).
//!
//! It only composes other modules' reads: `editions` finds and orders
//! Editions, `series` says which are the same tome, and `items` who holds
//! them. Only `discord` depends on this module.

use std::collections::HashMap;

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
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

/// A User who has the Edition in their Library without owning it.
#[derive(Serialize, ToSchema)]
pub(crate) struct OtherHolder {
    user: libraries::Owner,
    /// Their Library, to open it at this Library Item.
    library_id: Uuid,
    item_id: Uuid,
    /// `borrowed` (they may have given it back) or `wishlist`, never `owned`.
    ownership: Ownership,
}

/// Another Edition of the same tome, with who holds it.
#[derive(Serialize, ToSchema)]
pub(crate) struct SameTomeEdition {
    edition: Edition,
    mine: Option<HeldItem>,
    owners: Vec<EditionOwner>,
    /// The other Users with it as borrowed (given back or not) or on their
    /// Wishlist, ordered as the owners are.
    others: Vec<OtherHolder>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct EditionHolders {
    /// Null when your Library has no item for this Edition.
    mine: Option<HeldItem>,
    /// By display name, those without one last.
    owners: Vec<EditionOwner>,
    /// The other Users with it as borrowed (given back or not) or on their
    /// Wishlist, ordered as the owners are.
    others: Vec<OtherHolder>,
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

/// What is held of one Edition, as one viewer sees it.
#[derive(Default)]
struct Held {
    mine: Option<HeldItem>,
    owners: Vec<EditionOwner>,
    others: Vec<OtherHolder>,
}

/// Split what is held of one Edition into the viewer's own item, the other
/// owners and everyone else, keeping their order.
fn split(held: Vec<Holding>, viewer: UserId) -> Held {
    let mut split = Held::default();
    for h in held {
        if h.owner.id() == viewer {
            split.mine = Some(HeldItem {
                item_id: h.item_id,
                ownership: h.ownership,
                lent: h.lent,
            });
        } else if h.ownership == Ownership::Owned {
            split.owners.push(h.into());
        } else {
            split.others.push(OtherHolder {
                user: h.owner,
                library_id: h.library_id,
                item_id: h.item_id,
                ownership: h.ownership,
            });
        }
    }
    split
}

/// Who owns this Edition?
///
/// Your own item for it, whatever its ownership, the other Users who own it,
/// each with whether their item is lent out, and, apart from the owners, the
/// other Users who have it as borrowed (given back or not) or on their Wishlist.
/// The same tome lists the other Editions at exactly the same position in a
/// Series, each with your item, its owners and those others under the same rules.
#[utoipa::path(
    get,
    operation_id = "get_edition_holders",
    path = "/editions/{id}/holders",
    tag = "editions",
    params(("id" = Uuid, Path, description = "Edition id")),
    responses(
        (status = 200, description = "Your item, the other owners, and the Users with it as borrowed or on their Wishlist, for this Edition and the others of the same tome", body = EditionHolders),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<EditionId>,
) -> Result<Json<EditionHolders>, ApiError> {
    editions::require(&state.db, id).await?;
    let tome = memberships::sharing_a_place(&state.db, id).await?;
    let same_tome = editions::in_order(&state.db, &tome).await?;
    let ids: Vec<Uuid> = std::iter::once(id.get())
        .chain(same_tome.iter().copied())
        .collect();
    let mut held: HashMap<Uuid, Vec<Holding>> = HashMap::new();
    for h in items::holdings(&state.db, &ids).await? {
        held.entry(h.edition_id).or_default().push(h);
    }
    let mut held_of = |edition: Uuid| split(held.remove(&edition).unwrap_or_default(), user.id);

    let Held {
        mine,
        owners,
        others,
    } = held_of(id.get());
    let mut editions = if same_tome.is_empty() {
        HashMap::new()
    } else {
        editions::by_ids(&mut *state.db.acquire().await?, &same_tome).await?
    };
    let same_tome = same_tome
        .into_iter()
        .filter_map(|other| {
            let edition = editions.remove(&other)?;
            let Held {
                mine,
                owners,
                others,
            } = held_of(other);
            Some(SameTomeEdition {
                edition,
                mine,
                owners,
                others,
            })
        })
        .collect();
    Ok(Json(EditionHolders {
        mine,
        owners,
        others,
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

/// An Edition someone owns, and the items that make it so.
pub(crate) struct Owned {
    pub(crate) edition_id: Uuid,
    /// Never empty. By display name, those without one last.
    pub(crate) holdings: Vec<Holding>,
}

/// Every Edition `typed` finds that someone owns, by title. Which are shown, and
/// how many, is the caller's to choose, and only those need to be built.
pub(crate) async fn owned(db: &PgPool, typed: &str) -> Result<Vec<Owned>, ApiError> {
    let found = editions::search(db, typed).await?;
    let mut held: HashMap<Uuid, Vec<Holding>> = HashMap::new();
    for h in items::holdings(db, &found).await? {
        if h.ownership == Ownership::Owned {
            held.entry(h.edition_id).or_default().push(h);
        }
    }
    let ids: Vec<Uuid> = held.keys().copied().collect();
    let ids = editions::by_title(db, &ids, ids.len()).await?;
    Ok((ids.into_iter())
        .filter_map(|edition_id| {
            let holdings = held.remove(&edition_id)?;
            Some(Owned {
                edition_id,
                holdings,
            })
        })
        .collect())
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
    let mut found = owned(&state.db, &q).await?;
    let more = found.len() > MOST_FOUND;
    found.truncate(MOST_FOUND);
    let ids: Vec<Uuid> = found.iter().map(|owned| owned.edition_id).collect();
    let mut editions = editions::by_ids(&mut *state.db.acquire().await?, &ids).await?;
    let listed = found
        .into_iter()
        .filter_map(|owned| {
            Some(OwnedEdition {
                edition: editions.remove(&owned.edition_id)?,
                owners: owned.holdings.into_iter().map(EditionOwner::from).collect(),
            })
        })
        .collect();
    Ok(Json(OwnedEditions {
        editions: listed,
        more,
    }))
}
