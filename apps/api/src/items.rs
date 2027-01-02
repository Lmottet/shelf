//! Library Items: one Edition in one Library, owned, borrowed or on the
//! Wishlist, with the owner's rating and notes.
//!
//! Two shapes leave this module. [`LibraryItemView`] is an item of a viewed
//! Library; [`OwnLibraryItem`] adds the current Reading and when the item was
//! added, and is only built for the
//! owner, whom every write names in its own WHERE clause. Its owner and their
//! Circle may read a Library, notes included (ADR 0019).
//!
//! Both shapes show where the owner stands in a book being read: the current
//! position of the current Reading while it is open, never its history.
//!
//! [`holdings`] is a third, narrower read, for "who owns this?": which items
//! there are of some Editions. It shares their query, so that `lent` is selected in one place.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    day::Day,
    editions::{self, Edition},
    error::{ApiError, Problem, on_constraint},
    extract::{Json, Patch, Path},
    ids::{EditionId, LibraryId, LibraryItemId, TagId, UserId},
    libraries::{self, Library, Owner},
    loans,
    progress::{self, Progress},
    state::AppState,
    tags::{self, Tag},
    users::UserName,
};

const MAX_NOTES_CHARS: usize = crate::limits::NOTES_CHARS;

/// Free text on a Library Item: its notes and a Quote's comment share the cap.
pub(crate) fn check_free_text(field: &str, text: Option<&str>) -> Result<(), ApiError> {
    if text.is_some_and(|t| t.chars().count() > MAX_NOTES_CHARS) {
        return Err(ApiError::Validation(format!(
            "{field} must be at most {MAX_NOTES_CHARS} characters"
        )));
    }
    Ok(())
}

// Where a Library Item stands, derived from its current Reading (see `readings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum ReadingStatus {
    NotStarted,
    Reading,
    Finished,
    /// The current Reading was abandoned (did not finish).
    Abandoned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Outcome {
    Finished,
    Abandoned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
// The doc comment is the contract's description.
/// Whether the Edition is owned, borrowed or on the Wishlist.
pub(crate) enum Ownership {
    Owned,
    /// Held, or once held, without owning it: a friend's copy, a library's.
    Borrowed,
    /// Wanted but not owned yet.
    Wishlist,
}

/// One Library Item as a viewer sees it: Edition metadata, ownership
/// (Wishlist marked), rating and Tags, and notes.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryItemView {
    id: Uuid,
    edition: Edition,
    ownership: Ownership,
    /// Derived from the current Reading: an open one, else the newest.
    reading_status: ReadingStatus,
    /// 1 to 5, or null when unrated.
    rating: Option<i16>,
    notes: Option<String>,
    /// Whether a lent Loan is open on it.
    lent: bool,
    tags: Vec<Tag>,
    /// Where the owner stands: the latest Progress entry of the current Reading
    /// while `reading_status` is `reading`, or null.
    progress: Option<Progress>,
}

/// The Reading that decides a Library Item's `reading_status`.
#[derive(Serialize, ToSchema)]
pub(crate) struct CurrentReading {
    id: Uuid,
    /// `YYYY-MM-DD`, or null when unknown.
    #[schema(value_type = Option<String>, format = Date)]
    started_on: Option<Day>,
    /// `YYYY-MM-DD`; null while in progress, and when the date the Reading
    /// ended is unknown.
    #[schema(value_type = Option<String>, format = Date)]
    finished_on: Option<Day>,
    /// Null exactly while the Reading is in progress; `finished_on` is null
    /// then, and when the date it ended is unknown.
    outcome: Option<Outcome>,
}

/// One of your own Library Items, with your notes.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnLibraryItem {
    id: Uuid,
    edition: Edition,
    ownership: Ownership,
    /// Derived from the current Reading: an open one, else the newest.
    reading_status: ReadingStatus,
    /// 1 to 5, or null when unrated.
    rating: Option<i16>,
    notes: Option<String>,
    /// Whether a lent Loan is open on it.
    lent: bool,
    tags: Vec<Tag>,
    /// The latest Progress entry of the current Reading while `reading_status`
    /// is `reading`, or null.
    progress: Option<Progress>,
    /// The Reading that decides `reading_status`, or null when there is none.
    current_reading: Option<CurrentReading>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// A Library as seen by another User: the header and its items.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryView {
    library: Library,
    items: Vec<crate::items::LibraryItemView>,
}

/// What `assemble` fetches for one item row.
struct ItemIds {
    item: Uuid,
    edition: Uuid,
    /// The current Reading, while it is open.
    open_reading: Option<Uuid>,
}

/// Turn item rows into items of either shape: fetch every row's Edition, Tags
/// (alphabetical) and current position in one query each, then `build` each
/// item. `ids` names what to fetch for a row.
async fn assemble<R, T>(
    db: &mut sqlx::PgConnection,
    rows: Vec<R>,
    ids: impl Fn(&R) -> ItemIds,
    mut build: impl FnMut(R, Edition, Vec<Tag>, Option<Progress>) -> T,
) -> Result<Vec<T>, ApiError> {
    let item_ids: Vec<_> = rows.iter().map(|r| ids(r).item).collect();
    let edition_ids: Vec<_> = rows.iter().map(|r| ids(r).edition).collect();
    let reading_ids: Vec<_> = rows.iter().filter_map(|r| ids(r).open_reading).collect();
    let mut editions = editions::by_ids(&mut *db, &edition_ids).await?;
    let mut tags = tags::of_items(&mut *db, &item_ids).await?;
    let mut progress = progress::of_readings(&mut *db, &reading_ids).await?;
    rows.into_iter()
        .map(|r| {
            let ids = ids(&r);
            let edition = editions.remove(&ids.edition).ok_or_else(|| {
                ApiError::from(anyhow::anyhow!("item refers to a missing Edition"))
            })?;
            let tags = tags.remove(&ids.item).unwrap_or_default();
            let progress = ids.open_reading.and_then(|id| progress.remove(&id));
            Ok(build(r, edition, tags, progress))
        })
        .collect()
}

/// `query!(..)` for item rows: what every reader takes, then `$columns`, for the
/// items `$filter` picks, oldest first unless `order_by` says otherwise.
/// `s` is the status view, whose `reading_id` and dates are the current
/// Reading, all null without one; `open_reading` is its id while it is in
/// progress. The one place an item's `lent` is selected.
macro_rules! item_query {
    ($columns:tt, $filter:tt, order_by $order:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query!(
            r#"SELECT i.id, i.edition_id, i.ownership AS "ownership: Ownership", i.rating,
                      s.status AS "reading_status!: ReadingStatus",
                      CASE WHEN s.status = 'reading' THEN s.reading_id END AS "open_reading?",
                      EXISTS (SELECT 1 FROM loans o
                              WHERE o.library_item_id = i.id AND o.returned_on IS NULL
                                AND o.direction = 'lent') AS "lent!" "#
                + $columns
                + " FROM library_items i
                    JOIN library_item_reading_status s ON s.library_item_id = i.id
                    WHERE "
                + $filter
                + " ORDER BY "
                + $order,
            $($arg),*
        )
    };
    ($columns:tt, $filter:tt $(, $arg:expr)* $(,)?) => {
        item_query!($columns, $filter, order_by "i.created_at, i.id" $(, $arg)*)
    };
}

/// One item of an Edition: who has it and how.
pub(crate) struct Holding {
    pub(crate) edition_id: Uuid,
    pub(crate) item_id: Uuid,
    pub(crate) library_id: Uuid,
    pub(crate) owner: Owner,
    pub(crate) ownership: Ownership,
    pub(crate) reading_status: ReadingStatus,
    pub(crate) lent: bool,
}

/// The items of these Editions, whatever their ownership, in every Library. By
/// owner's display name, those without one last, then by owner.
pub(crate) async fn holdings(
    db: &sqlx::PgPool,
    viewer: UserId,
    editions: &[Uuid],
) -> Result<Vec<Holding>, ApiError> {
    let rows = item_query!(
        ", i.library_id, i.user_id,
           (SELECT u.display_name::text FROM users u WHERE u.id = i.user_id) AS display_name",
        "i.edition_id = ANY($1) AND in_circle($2, i.user_id)",
        order_by "(SELECT u.display_name FROM users u WHERE u.id = i.user_id), i.user_id",
        editions,
        viewer.get(),
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Holding {
            edition_id: r.edition_id,
            item_id: r.id,
            library_id: r.library_id,
            owner: Owner::new(r.user_id, r.display_name),
            ownership: r.ownership,
            reading_status: r.reading_status,
            lent: r.lent,
        })
        .collect())
}

/// An item being read, and whose it is.
pub(crate) struct BeingRead {
    pub(crate) item_id: Uuid,
    pub(crate) edition_id: Uuid,
    pub(crate) library_id: Uuid,
    pub(crate) owner: UserName,
    /// The current Reading.
    pub(crate) reading_id: Uuid,
}

/// The items whose Reading status is `reading`, whatever their ownership, in
/// the Libraries of `viewer`'s Circle but those of Users without a display name. By
/// display name, then User; each User's items oldest first.
pub(crate) async fn being_read(
    db: impl sqlx::PgExecutor<'_>,
    viewer: UserId,
) -> Result<Vec<BeingRead>, ApiError> {
    let rows = item_query!(
        r#", i.library_id, i.user_id,
           (SELECT u.display_name::text FROM users u WHERE u.id = i.user_id) AS "display_name?""#,
        "s.status = 'reading' AND i.user_id <> $1 AND in_circle($1, i.user_id)
         AND EXISTS (SELECT 1 FROM users u
                     WHERE u.id = i.user_id AND u.display_name IS NOT NULL)",
        order_by "(SELECT u.display_name FROM users u WHERE u.id = i.user_id),
                  i.user_id, i.created_at, i.id",
        viewer.get(),
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            // Both are there: the filter asks for a name, and `reading` means
            // the current Reading is open.
            Some(BeingRead {
                item_id: r.id,
                edition_id: r.edition_id,
                library_id: r.library_id,
                owner: UserName {
                    id: r.user_id,
                    display_name: r.display_name?,
                },
                reading_id: r.open_reading?,
            })
        })
        .collect())
}

/// Which of a Library's items [`editions_on`] is after.
#[derive(Clone, Copy)]
pub(crate) enum Only {
    Status(ReadingStatus),
    Owned(Ownership),
}

/// The Editions of the items `only` picks in a Library, in the order its items
/// are listed. Who may read them is the caller's call.
pub(crate) async fn editions_on(
    db: &sqlx::PgPool,
    library: LibraryId,
    only: Only,
) -> Result<Vec<Edition>, ApiError> {
    let (status, ownership) = match only {
        Only::Status(status) => (Some(status), None),
        Only::Owned(ownership) => (None, Some(ownership)),
    };
    let mut db = db.acquire().await?;
    let rows = item_query!(
        "",
        "i.library_id = $1 AND ($2::text IS NULL OR s.status = $2)
           AND ($3::text IS NULL OR i.ownership = $3)",
        library.get(),
        status as Option<ReadingStatus>,
        ownership as Option<Ownership>,
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.edition_id).collect();
    let mut editions = editions::by_ids(&mut db, &ids).await?;
    Ok(ids.iter().filter_map(|id| editions.remove(id)).collect())
}

/// The items of a Library as anyone else reads them.
async fn view_items(
    db: &sqlx::PgPool,
    library: LibraryId,
) -> Result<Vec<LibraryItemView>, ApiError> {
    let mut db = db.acquire().await?;
    let rows = item_query!(", i.notes", "i.library_id = $1", library.get(),)
        .fetch_all(&mut *db)
        .await?;
    assemble(
        &mut db,
        rows,
        |r| ItemIds {
            item: r.id,
            edition: r.edition_id,
            open_reading: r.open_reading,
        },
        |r, edition, tags, progress| LibraryItemView {
            id: r.id,
            edition,
            ownership: r.ownership,
            reading_status: r.reading_status,
            rating: r.rating,
            notes: r.notes,
            lent: r.lent,
            tags,
            progress,
        },
    )
    .await
}

/// The usual 404 unless `item` is in `user`'s Library. Another User's item
/// answers exactly like a missing one. Only for reads that could not tell "no
/// rows" from "not yours"; a write puts the owner in its own WHERE clause.
pub(crate) async fn require_own_item(
    db: &sqlx::PgPool,
    user: UserId,
    item: LibraryItemId,
) -> Result<(), ApiError> {
    sqlx::query_scalar!(
        "SELECT id FROM library_items WHERE id = $1 AND user_id = $2",
        item.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?
    .map(|_| ())
    .ok_or(ApiError::NotFound)
}

/// The usual 404 unless `item` is in this Library.
pub(crate) async fn require_item_in(
    db: &sqlx::PgPool,
    library: LibraryId,
    item: LibraryItemId,
) -> Result<(), ApiError> {
    sqlx::query_scalar!(
        "SELECT id FROM library_items WHERE id = $1 AND library_id = $2",
        item.get(),
        library.get(),
    )
    .fetch_optional(db)
    .await?
    .map(|_| ())
    .ok_or(ApiError::NotFound)
}

/// What the item is now, its row locked until the transaction ends: a change
/// of ownership and a new or reopened Loan take turns (see `loans`). Another
/// User's item is the usual 404.
pub(crate) async fn lock_own_item(
    db: &mut sqlx::PgConnection,
    user: UserId,
    item: LibraryItemId,
) -> Result<Ownership, ApiError> {
    sqlx::query_scalar!(
        r#"SELECT ownership AS "ownership: Ownership" FROM library_items
           WHERE id = $1 AND user_id = $2
           FOR NO KEY UPDATE"#,
        item.get(),
        user.get(),
    )
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)
}

/// `user`'s item for `edition`, borrowed from now on, its row locked until the
/// transaction ends: a new one (`true`), their Wishlist one turned borrowed
/// with all it holds, or the one they already borrow. An owned one is refused.
pub(crate) async fn borrow(
    db: &mut sqlx::PgConnection,
    user: UserId,
    edition: EditionId,
    now: OffsetDateTime,
) -> Result<(LibraryItemId, bool), ApiError> {
    let new = LibraryItemId::new();
    // The update changes nothing: it locks and returns a row already there.
    let row = sqlx::query!(
        r#"INSERT INTO library_items
               (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
           SELECT $1, l.id, l.user_id, $3, $4, $5, $5 FROM libraries l WHERE l.user_id = $2
           ON CONFLICT (library_id, edition_id) DO UPDATE SET updated_at = library_items.updated_at
           RETURNING id, ownership AS "ownership: Ownership""#,
        new.get(),
        user.get(),
        edition.get(),
        Ownership::Borrowed as Ownership,
        now,
    )
    .fetch_one(&mut *db)
    .await?;
    match row.ownership {
        Ownership::Owned => return Err(ApiError::ALREADY_OWNED),
        Ownership::Wishlist => {
            sqlx::query!(
                "UPDATE library_items SET ownership = $2, updated_at = $3
                 WHERE id = $1 AND user_id = $4",
                row.id,
                Ownership::Borrowed as Ownership,
                now,
                user.get(),
            )
            .execute(db)
            .await?;
        }
        Ownership::Borrowed => {}
    }
    Ok((LibraryItemId::from(row.id), row.id == new.get()))
}

/// `user`'s own items (with notes), all of them or just `item`.
async fn own_items(
    db: &mut sqlx::PgConnection,
    user: UserId,
    item: Option<LibraryItemId>,
) -> Result<Vec<OwnLibraryItem>, ApiError> {
    let rows = item_query!(
        r#", i.notes, i.created_at, s.reading_id AS "current_id?",
           s.started_on AS "started_on?: Day", s.finished_on AS "finished_on?: Day",
           s.outcome AS "outcome?: Outcome" "#,
        "i.user_id = $1 AND ($2::uuid IS NULL OR i.id = $2)",
        user.get(),
        item.map(LibraryItemId::get),
    )
    .fetch_all(&mut *db)
    .await?;
    assemble(
        db,
        rows,
        |r| ItemIds {
            item: r.id,
            edition: r.edition_id,
            open_reading: r.open_reading,
        },
        |r, edition, tags, progress| OwnLibraryItem {
            id: r.id,
            edition,
            ownership: r.ownership,
            reading_status: r.reading_status,
            rating: r.rating,
            notes: r.notes,
            lent: r.lent,
            tags,
            progress,
            current_reading: r.current_id.map(|id| CurrentReading {
                id,
                started_on: r.started_on,
                finished_on: r.finished_on,
                outcome: r.outcome,
            }),
            created_at: r.created_at,
        },
    )
    .await
}

pub(crate) async fn own_item(
    db: &mut sqlx::PgConnection,
    user: UserId,
    item: LibraryItemId,
) -> Result<OwnLibraryItem, ApiError> {
    own_items(db, user, Some(item))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddItem {
    /// Any Edition, a manual one included.
    #[schema(value_type = Uuid)]
    edition_id: EditionId,
    ownership: Ownership,
}

/// Add an Edition to your Library.
///
/// One Library Item per Edition: adding it again is a conflict. A collector's
/// and a standard Edition are different Editions, so both can be added.
/// Retrying an add whose answer was lost is safe: if the first one went
/// through, the retry answers 409 (code `conflict`), adds nothing and leaves
/// the item as it is. The Edition already being in your Library is the only
/// 409 of this operation, so a client retrying an add may treat any 409 from
/// it as done.
#[utoipa::path(
    post,
    operation_id = "add_library_item",
    path = "/me/library/items",
    tag = "items",
    request_body = AddItem,
    responses(
        (status = 201, description = "The new Library Item", body = OwnLibraryItem),
        (status = 404, description = "No such Edition", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The Edition is already in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Unknown ownership", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn add(
    user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<AddItem>,
) -> Result<(StatusCode, Json<OwnLibraryItem>), ApiError> {
    editions::require(&state.db, input.edition_id).await?;
    let mut tx = state.db.begin().await?;
    let id = LibraryItemId::new();
    let now = state.clock.now();
    let inserted = sqlx::query!(
        "INSERT INTO library_items
             (id, library_id, user_id, edition_id, ownership, created_at, updated_at)
         SELECT $1, l.id, l.user_id, $3, $4, $5, $5 FROM libraries l WHERE l.user_id = $2
         ON CONFLICT (library_id, edition_id) DO NOTHING",
        id.get(),
        user.id.get(),
        input.edition_id.get(),
        input.ownership as Ownership,
        now,
    )
    .execute(&mut *tx)
    .await
    // A manual Edition deleted since it was checked.
    .map_err(on_constraint(
        "library_items_edition_id_fkey",
        ApiError::NotFound,
    ))?;
    if inserted.rows_affected() == 0 {
        // Clients count any 409 here as a replayed add that is done: a second
        // 409 first needs a code of its own for this one.
        return Err(ApiError::Conflict(
            "this Edition is already in your Library".into(),
        ));
    }
    let item = own_item(&mut tx, user.id, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

/// List your Library Items.
///
/// Oldest first, with your notes.
#[utoipa::path(
    get,
    operation_id = "list_library_items",
    path = "/me/library/items",
    tag = "items",
    responses(
        (status = 200, description = "Your Library Items", body = Vec<OwnLibraryItem>),
    )
)]
pub(crate) async fn list_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<OwnLibraryItem>>, ApiError> {
    let mut db = state.db.acquire().await?;
    Ok(Json(own_items(&mut db, user.id, None).await?))
}

/// A change to one of your items. Absent fields stay; `null` clears the
/// rating or the notes.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateItem {
    /// Owned, borrowed or Wishlist. Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<Ownership>)]
    ownership: Patch<Ownership>,
    /// 1 to 5, or null to clear.
    #[serde(default)]
    #[schema(value_type = Option<i16>)]
    rating: Patch<i16>,
    /// Up to 20000 characters, or null to clear.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    notes: Patch<String>,
}

/// Update one of your Library Items.
///
/// Change the ownership, set or clear the rating (1 to 5), set or clear the
/// notes. The ownership stays while the item has an open Loan, or is
/// linked to an open Loan another User made to you. Another User's item is a 404.
#[utoipa::path(
    patch,
    operation_id = "update_library_item",
    path = "/me/library/items/{id}",
    tag = "items",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = UpdateItem,
    responses(
        (status = 200, description = "The updated Library Item", body = OwnLibraryItem),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "A change of ownership while the item has an open Loan, or is linked to an open Loan made to you (`loan_open`)", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Rating outside 1 to 5, notes too long, or ownership null", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryItemId>,
    Json(input): Json<UpdateItem>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    let ownership = input.ownership.required("ownership")?;
    if input
        .rating
        .as_value()
        .is_some_and(|r| !(1..=5).contains(r))
    {
        return Err(ApiError::Validation("rating must be 1 to 5".into()));
    }
    check_free_text("notes", input.notes.as_value().map(String::as_str))?;
    let mut tx = state.db.begin().await?;
    if let Some(wanted) = ownership
        && lock_own_item(&mut tx, user.id, id).await? != wanted
        && loans::open::on_item(&mut tx, id).await?
    {
        return Err(ApiError::LOAN_OPEN);
    }
    let done = sqlx::query!(
        "UPDATE library_items i SET
             ownership = COALESCE($3, ownership),
             rating = CASE WHEN $4 THEN $5 ELSE rating END,
             notes = CASE WHEN $6 THEN $7 ELSE notes END,
             updated_at = $8
         WHERE i.id = $1 AND i.user_id = $2",
        id.get(),
        user.id.get(),
        ownership as Option<Ownership>,
        input.rating.is_given(),
        input.rating.as_value().copied(),
        input.notes.is_given(),
        input.notes.as_value(),
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let item = own_item(&mut tx, user.id, id).await?;
    tx.commit().await?;
    Ok(Json(item))
}

/// Remove one of your Library Items.
///
/// The Edition itself stays in the catalogue. Another User's item is a 404.
#[utoipa::path(
    delete,
    operation_id = "remove_library_item",
    path = "/me/library/items/{id}",
    tag = "items",
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 204, description = "The item is removed"),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryItemId>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM library_items WHERE id = $1 AND user_id = $2",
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

/// View a Library.
///
/// Read-only.
#[utoipa::path(
    get,
    operation_id = "view_library",
    path = "/libraries/{id}",
    tag = "libraries",
    params(("id" = Uuid, Path, description = "Library id")),
    responses(
        (status = 200, description = "The Library and its items", body = LibraryView),
        (status = 404, description = "No such Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn view(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
) -> Result<Json<LibraryView>, ApiError> {
    let library = libraries::read_one(&state.db, user.id, id).await?;
    let items = view_items(&state.db, id).await?;
    Ok(Json(LibraryView { library, items }))
}

/// Apply a Tag to one of your Library Items.
///
/// Idempotent. Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    put,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 200, description = "The item with its Tags", body = OwnLibraryItem),
        (status = 404, description = "No such item in your Library, or no such Tag", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn apply_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(LibraryItemId, TagId)>,
) -> Result<Json<OwnLibraryItem>, ApiError> {
    // Applying it twice still touches a row, so no row means no such item in
    // the caller's Library, or no such Tag.
    let mut tx = state.db.begin().await?;
    let done = sqlx::query!(
        "INSERT INTO item_tags (library_item_id, tag_id)
         SELECT i.id, t.id
         FROM library_items i
         JOIN tags t ON t.id = $2
         WHERE i.id = $1 AND i.user_id = $3
         ON CONFLICT (library_item_id, tag_id) DO UPDATE SET tag_id = EXCLUDED.tag_id",
        item.get(),
        tag.get(),
        user.id.get(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let item = own_item(&mut tx, user.id, item).await?;
    tx.commit().await?;
    Ok(Json(item))
}

/// Remove a Tag from one of your Library Items.
///
/// Another User's item is a 404, exactly like a missing one.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/tags/{tag_id}",
    tag = "tags",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("tag_id" = Uuid, Path, description = "Tag id"),
    ),
    responses(
        (status = 204, description = "The Tag is no longer on the item"),
        (status = 404, description = "No such item in your Library, or the Tag is not on it", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn detach_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, tag)): Path<(LibraryItemId, TagId)>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM item_tags it USING library_items i
         WHERE it.library_item_id = $1 AND it.tag_id = $2
           AND i.id = it.library_item_id AND i.user_id = $3",
        item.get(),
        tag.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
