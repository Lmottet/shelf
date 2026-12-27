//! What the group is reading now: the other Users' books whose Reading status is
//! `reading`, by person, the most recently active first, with no dates.
//!
//! It only composes other modules' reads: `items` says which books are being
//! read and by whom, `progress` where each stands and when it last moved, and
//! `editions` what the book is. Nothing depends on this module.

use std::cmp::Reverse;

use axum::extract::State;
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    day::Day,
    editions::{self, Edition},
    error::ApiError,
    extract::Json,
    items,
    progress::{self, ReadingPosition},
    state::AppState,
    users::UserName,
};

/// A book someone is reading.
#[derive(Serialize, ToSchema)]
pub(crate) struct BookBeingRead {
    edition: Edition,
    /// Their Library Item.
    item_id: Uuid,
    /// The latest Progress entry of the current Reading, or null when nothing is
    /// logged.
    progress: Option<ReadingPosition>,
}

/// Another User and what they are reading.
#[derive(Serialize, ToSchema)]
pub(crate) struct PersonReading {
    user: UserName,
    /// Their Library, to open it at one of these books.
    library_id: Uuid,
    /// The most recently active first.
    books: Vec<BookBeingRead>,
}

/// A person while their books are gathered, each with the day it was last
/// active.
struct Gathered {
    user: UserName,
    library_id: Uuid,
    books: Vec<(Option<Day>, BookBeingRead)>,
}

/// List what the others are reading now.
///
/// Every other User with a display name who has a book whose Reading status is
/// `reading`, owned or not. A person was last active on the latest day one of
/// their open Readings was started or logged on; people, and each person's
/// books, come most recently active first, those with no such day last. No time
/// limit applies, and no dates are answered.
#[utoipa::path(
    get,
    operation_id = "list_reading_now",
    path = "/libraries/reading",
    tag = "libraries",
    responses(
        (status = 200, description = "The others who are reading, with their books; empty when nobody is", body = Vec<PersonReading>),
    )
)]
pub(crate) async fn list(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<PersonReading>>, ApiError> {
    let mut db = state.db.acquire().await?;
    let being_read = items::being_read(&mut *db, user.id).await?;
    let item_ids: Vec<Uuid> = being_read.iter().map(|b| b.item_id).collect();
    let edition_ids: Vec<Uuid> = being_read.iter().map(|b| b.edition_id).collect();
    let reading_ids: Vec<Uuid> = being_read.iter().map(|b| b.reading_id).collect();
    let last_days = progress::last_days(&mut *db, &item_ids).await?;
    let mut positions = progress::of_readings(&mut *db, &reading_ids).await?;
    let editions = editions::by_ids(&mut db, &edition_ids).await?;

    // Each person with their books and the day of each, in the order ties keep.
    let mut people: Vec<Gathered> = Vec::new();
    for read in being_read {
        // Cloned: two people may be reading one Edition.
        let edition = editions
            .get(&read.edition_id)
            .cloned()
            .ok_or_else(|| ApiError::from(anyhow::anyhow!("item refers to a missing Edition")))?;
        let book = (
            last_days.get(&read.item_id).copied(),
            BookBeingRead {
                edition,
                item_id: read.item_id,
                progress: positions.remove(&read.reading_id).map(Into::into),
            },
        );
        match people.last_mut() {
            Some(person) if person.user.id == read.owner.id => person.books.push(book),
            _ => people.push(Gathered {
                user: read.owner,
                library_id: read.library_id,
                books: vec![book],
            }),
        }
    }
    // Stable sorts: newest first, `None` last, ties as they were read.
    for person in &mut people {
        person.books.sort_by_key(|(day, _)| Reverse(*day));
    }
    people.sort_by_key(|person| Reverse(person.books.first().and_then(|(day, _)| *day)));
    Ok(Json(
        people
            .into_iter()
            .map(|person| PersonReading {
                user: person.user,
                library_id: person.library_id,
                books: person.books.into_iter().map(|(_, book)| book).collect(),
            })
            .collect(),
    ))
}
