//! Quotes: passages a User copies into one of their Library Items, on any
//! ownership. A Quote is kept when the ownership changes and goes with the
//! item.
//!
//! Two shapes leave this module. [`Quote`] is the owner's, and every query for
//! it names the owner, so another User's item or Quote gives the same 404 as a
//! missing one. [`QuoteView`] is what a viewer of a Library gets: it has no
//! comment field and its query never selects the column.

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::{self, Edition},
    error::{ApiError, Problem, ProblemCode},
    extract::{Json, Patch, Path},
    ids::{LibraryId, LibraryItemId, QuoteId},
    items::{MAX_NOTES_CHARS, require_item_in, require_own_item},
    libraries,
    state::AppState,
    text,
};

/// The database's CHECKs say the same as these two.
const MAX_TEXT_CHARS: usize = 1_000;
const MAX_LOCATION_NUMBER: i32 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum QuoteLocationKind {
    Page,
    Chapter,
}

/// Where in the book a Quote is, whatever the Edition's Format.
#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct QuoteLocation {
    kind: QuoteLocationKind,
    #[schema(minimum = 1, maximum = 100_000)]
    number: i32,
}

/// One Quote as its owner sees it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Quote {
    id: Uuid,
    /// The Library Item the passage was copied into.
    library_item_id: Uuid,
    text: String,
    location: Option<QuoteLocation>,
    /// Private to the owner.
    comment: Option<String>,
    spoiler: bool,
    /// When the Quote was captured; it never changes.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// One Quote as a viewer of its Library sees it: never the comment.
#[derive(Serialize, ToSchema)]
pub(crate) struct QuoteView {
    id: Uuid,
    /// The Library Item the passage was copied into.
    library_item_id: Uuid,
    text: String,
    location: Option<QuoteLocation>,
    /// Whether the passage gives something away.
    spoiler: bool,
    /// When the Quote was captured; it never changes.
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// One of your own Quotes, with the book it comes from.
#[derive(Serialize, ToSchema)]
pub(crate) struct QuoteWithEdition {
    #[serde(flatten)]
    quote: Quote,
    /// The Edition of the Quote's Library Item.
    edition: Edition,
}

/// The two location columns, which the database keeps both set or both null.
fn location_of(kind: Option<QuoteLocationKind>, number: Option<i32>) -> Option<QuoteLocation> {
    kind.zip(number)
        .map(|(kind, number)| QuoteLocation { kind, number })
}

/// A row of `quotes`, the location still in its two columns.
struct Row {
    id: Uuid,
    library_item_id: Uuid,
    text: String,
    location_kind: Option<QuoteLocationKind>,
    location_number: Option<i32>,
    comment: Option<String>,
    spoiler: bool,
    created_at: OffsetDateTime,
}

impl From<Row> for Quote {
    fn from(r: Row) -> Self {
        Quote {
            id: r.id,
            library_item_id: r.library_item_id,
            text: r.text,
            location: location_of(r.location_kind, r.location_number),
            comment: r.comment,
            spoiler: r.spoiler,
            created_at: r.created_at,
        }
    }
}

/// `query_as!(Row, ..)` with the columns filled in between `$before` and
/// `$after`. The table is always called `q`.
macro_rules! quote_query {
    ($before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::query_as!(
            Row,
            $before
                + r#" q.id, q.library_item_id, q.text,
                      q.location_kind AS "location_kind: QuoteLocationKind",
                      q.location_number, q.comment, q.spoiler, q.created_at "#
                + $after,
            $($arg),*
        )
    };
}

fn quote_text(raw: &str) -> Result<String, ApiError> {
    text::typed(raw, MAX_TEXT_CHARS).ok_or(ApiError::Refused {
        code: ProblemCode::QuoteText,
        detail: "text must be 1 to 1000 characters".into(),
    })
}

fn check_location(location: Option<&QuoteLocation>) -> Result<(), ApiError> {
    if location.is_some_and(|l| !(1..=MAX_LOCATION_NUMBER).contains(&l.number)) {
        return Err(ApiError::Validation(format!(
            "location.number must be 1 to {MAX_LOCATION_NUMBER}"
        )));
    }
    Ok(())
}

fn check_comment(comment: Option<&String>) -> Result<(), ApiError> {
    if comment.is_some_and(|c| c.chars().count() > MAX_NOTES_CHARS) {
        return Err(ApiError::Validation(format!(
            "comment must be at most {MAX_NOTES_CHARS} characters"
        )));
    }
    Ok(())
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewQuote {
    /// The passage, 1 to 1000 characters once trimmed.
    text: String,
    location: Option<QuoteLocation>,
    /// Private text up to 20000 characters.
    comment: Option<String>,
    /// Whether the passage gives something away. False when left out.
    #[serde(default)]
    spoiler: bool,
}

/// Add a Quote to one of your Library Items.
///
/// Allowed on any item, Wishlist included. The text is trimmed. The location
/// is not checked against the Edition. Another User's item is a 404.
#[utoipa::path(
    post,
    path = "/me/library/items/{id}/quotes",
    tag = "quotes",
    params(("id" = Uuid, Path, description = "Library Item id")),
    request_body = NewQuote,
    responses(
        (status = 201, description = "The new Quote", body = Quote),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Text blank or too long, location number out of range, or comment too long", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn add_quote(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
    Json(input): Json<NewQuote>,
) -> Result<(StatusCode, Json<Quote>), ApiError> {
    let text = quote_text(&input.text)?;
    check_location(input.location.as_ref())?;
    check_comment(input.comment.as_ref())?;
    let row = quote_query!(
        "INSERT INTO quotes AS q
             (id, library_item_id, text, location_kind, location_number, comment, spoiler,
              created_at, updated_at)
         SELECT $1, i.id, $4, $5, $6, $7, $8, $9, $9
         FROM library_items i
         WHERE i.id = $2 AND i.user_id = $3
         RETURNING",
        "",
        QuoteId::new().get(),
        item.get(),
        user.id.get(),
        text,
        input.location.map(|l| l.kind) as Option<QuoteLocationKind>,
        input.location.map(|l| l.number),
        input.comment,
        input.spoiler,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

/// List the Quotes of one of your Library Items.
///
/// Newest first, with your private comments. Another User's item is a 404.
#[utoipa::path(
    get,
    path = "/me/library/items/{id}/quotes",
    tag = "quotes",
    params(("id" = Uuid, Path, description = "Library Item id")),
    responses(
        (status = 200, description = "The item's Quotes", body = Vec<Quote>),
        (status = 404, description = "No such item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_item_quotes(
    user: AuthUser,
    State(state): State<AppState>,
    Path(item): Path<LibraryItemId>,
) -> Result<Json<Vec<Quote>>, ApiError> {
    require_own_item(&state.db, user.id, item).await?;
    let rows = quote_query!(
        "SELECT",
        "FROM quotes q
         JOIN library_items i ON i.id = q.library_item_id
         WHERE q.library_item_id = $1 AND i.user_id = $2
         ORDER BY q.created_at DESC, q.id DESC",
        item.get(),
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Quote::from).collect()))
}

/// A change to one of your Quotes. Absent fields stay; `null` clears the
/// location or the comment.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateQuote {
    /// 1 to 1000 characters once trimmed. Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    text: Patch<String>,
    /// Kind and number together, or null to clear.
    #[serde(default)]
    #[schema(value_type = Option<QuoteLocation>)]
    location: Patch<QuoteLocation>,
    /// Private text up to 20000 characters, or null to clear.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    comment: Patch<String>,
    /// Not nullable.
    #[serde(default)]
    #[schema(value_type = Option<bool>)]
    spoiler: Patch<bool>,
}

/// Edit one of your Quotes.
///
/// Another User's item, or a Quote that is not on that item, is a 404.
#[utoipa::path(
    patch,
    path = "/me/library/items/{id}/quotes/{quote_id}",
    tag = "quotes",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("quote_id" = Uuid, Path, description = "Quote id"),
    ),
    request_body = UpdateQuote,
    responses(
        (status = 200, description = "The updated Quote", body = Quote),
        (status = 404, description = "No such Quote on an item in your Library", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Text blank, null or too long, location number out of range, comment too long, or spoiler null", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn update_quote(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, quote)): Path<(LibraryItemId, QuoteId)>,
    Json(input): Json<UpdateQuote>,
) -> Result<Json<Quote>, ApiError> {
    let text = input
        .text
        .required("text")?
        .map(|t| quote_text(&t))
        .transpose()?;
    let spoiler = input.spoiler.required("spoiler")?;
    check_location(input.location.as_value())?;
    check_comment(input.comment.as_value())?;
    let location = input.location.as_value();
    let row = quote_query!(
        "UPDATE quotes q SET
             text = COALESCE($4, text),
             location_kind = CASE WHEN $5 THEN $6 ELSE location_kind END,
             location_number = CASE WHEN $5 THEN $7 ELSE location_number END,
             comment = CASE WHEN $8 THEN $9 ELSE comment END,
             spoiler = COALESCE($10, spoiler),
             updated_at = $11
         FROM library_items i
         WHERE q.id = $1 AND q.library_item_id = $2
           AND i.id = q.library_item_id AND i.user_id = $3
         RETURNING",
        "",
        quote.get(),
        item.get(),
        user.id.get(),
        text,
        input.location.is_given(),
        location.map(|l| l.kind) as Option<QuoteLocationKind>,
        location.map(|l| l.number),
        input.comment.is_given(),
        input.comment.as_value(),
        spoiler,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row.into()))
}

/// Remove one of your Quotes.
///
/// Another User's item, or a Quote that is not on that item, is a 404.
#[utoipa::path(
    delete,
    path = "/me/library/items/{id}/quotes/{quote_id}",
    tag = "quotes",
    params(
        ("id" = Uuid, Path, description = "Library Item id"),
        ("quote_id" = Uuid, Path, description = "Quote id"),
    ),
    responses(
        (status = 204, description = "The Quote is removed"),
        (status = 404, description = "No such Quote on an item in your Library", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove_quote(
    user: AuthUser,
    State(state): State<AppState>,
    Path((item, quote)): Path<(LibraryItemId, QuoteId)>,
) -> Result<StatusCode, ApiError> {
    let done = sqlx::query!(
        "DELETE FROM quotes q USING library_items i
         WHERE q.id = $1 AND q.library_item_id = $2
           AND i.id = q.library_item_id AND i.user_id = $3",
        quote.get(),
        item.get(),
        user.id.get(),
    )
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// List all your Quotes.
///
/// Across your Library Items, newest first, each with its Edition and your
/// private comments.
#[utoipa::path(
    get,
    path = "/me/library/quotes",
    tag = "quotes",
    responses(
        (status = 200, description = "Your Quotes", body = Vec<QuoteWithEdition>),
    )
)]
pub(crate) async fn list_own_quotes(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<QuoteWithEdition>>, ApiError> {
    let rows = quote_query!(
        "SELECT",
        "FROM quotes q
         JOIN library_items i ON i.id = q.library_item_id
         WHERE i.user_id = $1
         ORDER BY q.created_at DESC, q.id DESC",
        user.id.get()
    )
    .fetch_all(&state.db)
    .await?;
    let item_ids: Vec<Uuid> = rows.iter().map(|r| r.library_item_id).collect();
    let edition_of: HashMap<Uuid, Uuid> = sqlx::query!(
        "SELECT id, edition_id FROM library_items WHERE user_id = $1 AND id = ANY($2)",
        user.id.get(),
        &item_ids
    )
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|i| (i.id, i.edition_id))
    .collect();
    let edition_ids: Vec<Uuid> = edition_of.values().copied().collect();
    let editions = editions::by_ids(&state.db, &edition_ids).await?;
    // An item removed since the first query has taken its Quotes with it.
    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                let edition = editions.get(edition_of.get(&r.library_item_id)?)?.clone();
                Some(QuoteWithEdition {
                    quote: r.into(),
                    edition,
                })
            })
            .collect(),
    ))
}

/// List the Quotes of one item in a Library.
///
/// Newest first, never with comments. A private Library that is not yours, an
/// unknown Library and an item that is not in this Library all answer the same
/// 404.
#[utoipa::path(
    get,
    path = "/libraries/{id}/items/{item_id}/quotes",
    tag = "quotes",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("item_id" = Uuid, Path, description = "Library Item id"),
    ),
    responses(
        (status = 200, description = "The item's Quotes", body = Vec<QuoteView>),
        (status = 404, description = "No such item in a Library you can see", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn list_library_item_quotes(
    user: AuthUser,
    State(state): State<AppState>,
    Path((library, item)): Path<(LibraryId, LibraryItemId)>,
) -> Result<Json<Vec<QuoteView>>, ApiError> {
    let (_, readable) = libraries::read_one(&state.db, user.id, library).await?;
    require_item_in(&state.db, readable, item).await?;
    let rows = sqlx::query!(
        r#"SELECT id, library_item_id, text,
                  location_kind AS "location_kind: QuoteLocationKind",
                  location_number, spoiler, created_at
           FROM quotes
           WHERE library_item_id = $1
           ORDER BY created_at DESC, id DESC"#,
        item.get(),
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| QuoteView {
                id: r.id,
                library_item_id: r.library_item_id,
                text: r.text,
                location: location_of(r.location_kind, r.location_number),
                spoiler: r.spoiler,
                created_at: r.created_at,
            })
            .collect(),
    ))
}
