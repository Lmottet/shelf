//! Series: named, ordered sets of Editions, shared by all Users and curated by
//! them. [`memberships`] owns which Editions are in one.

pub(crate) mod memberships;
pub(crate) mod seed;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser},
    authors::links,
    blog,
    editions::{self, Edition, Language},
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
    ids::{EditionId, SeriesId},
    meetings,
    state::AppState,
    text::Name,
    typeahead::{self, Counted},
};

use memberships::{Label, Place, Position};

#[derive(Serialize, ToSchema)]
pub(crate) struct Series {
    id: Uuid,
    name: String,
}

/// What a Series is to be called.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeriesName {
    /// Not blank, at most 500 characters.
    name: String,
}

/// Find or create a Series by name.
///
/// Any User may. A Series that has the name, case, accents and spacing aside,
/// is answered in place of a new one, the oldest of several.
#[utoipa::path(
    post,
    operation_id = "create_series",
    path = "/series",
    tag = "series",
    request_body = SeriesName,
    responses(
        (status = 200, description = "The Series that already has the name", body = Series),
        (status = 201, description = "The new Series", body = Series),
        (status = 422, description = "The name is blank or over 500 characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<SeriesName>,
) -> Result<(StatusCode, Json<Series>), ApiError> {
    let name = Name::typed(&input.name, "name")?;
    let mut tx = state.db.begin().await?;
    // As a scan or an import does: two requests for one name take turns.
    links::lock(&mut tx).await?;
    if let Some(known) = seed::lock_by_name(&mut tx, &name).await? {
        let series = sqlx::query_as!(
            Series,
            "SELECT id, name FROM series WHERE id = $1",
            known.get(),
        )
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(series)));
    }
    let id = SeriesId::new().get();
    sqlx::query!(
        "INSERT INTO series (id, name, created_at, updated_at) VALUES ($1, $2, $3, $3)",
        id,
        name.as_str(),
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let name = name.into_inner();
    Ok((StatusCode::CREATED, Json(Series { id, name })))
}

/// Suggest Series.
///
/// The Series whose name contains `q`, ignoring case, accents and spacing:
/// those starting with it first, then alphabetically, at most 20. Look here
/// before creating a new Series.
#[utoipa::path(
    get,
    operation_id = "search_series",
    path = "/series",
    tag = "series",
    params(("q" = String, Query, description = "What the User has typed of a name")),
    responses(
        (status = 200, description = "The suggested Series", body = Vec<Counted>),
        (status = 422, description = "`q` is blank", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn search(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(typed): Query<typeahead::Typed>,
) -> Result<Json<Vec<Counted>>, ApiError> {
    let key = typeahead::key(&state.db, &typed).await?;
    let found = typeahead::suggestions!(Counted, "series", "edition_series", "series_id", key)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(found))
}

/// List likely duplicate Series.
///
/// Those whose names differ only by case, accents, spaces, a leading "The" and
/// a closing "Trilogy", "Series" or "Saga", each group by itself. Nothing is
/// changed: an Admin merges the ones that are the same.
#[utoipa::path(
    get,
    operation_id = "list_lookalike_series",
    path = "/series/lookalikes",
    tag = "series",
    responses(
        (status = 200, description = "The groups, by name", body = Vec<Vec<Counted>>),
    )
)]
pub(crate) async fn lookalikes(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Vec<Counted>>>, ApiError> {
    let rows = sqlx::query!(
        r#"WITH keyed AS (
             SELECT id, name,
                    regexp_replace(regexp_replace(match_key, '^the ', ''), ' (trilogy|series|saga)$', '') AS key
             FROM series
           )
           SELECT k.key AS "key!", k.id, k.name,
                  (SELECT count(*) FROM edition_series es WHERE es.series_id = k.id)::int AS "books!"
           FROM keyed k
           WHERE k.key IN (SELECT key FROM keyed GROUP BY key HAVING count(*) > 1)
           ORDER BY k.key, k.name, k.id"#
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(typeahead::grouped(rows.into_iter().map(|row| {
        let one = Counted {
            id: row.id,
            name: row.name,
            books: row.books,
        };
        (row.key, one)
    }))))
}

/// Rename a Series.
///
/// Any User may, and the name need not be new.
#[utoipa::path(
    patch,
    operation_id = "rename_series",
    path = "/series/{id}",
    tag = "series",
    params(("id" = Uuid, Path, description = "Series id")),
    request_body = SeriesName,
    responses(
        (status = 200, description = "The renamed Series", body = Series),
        (status = 404, description = "No such Series", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The name is blank or over 500 characters", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn rename(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<SeriesId>,
    Json(input): Json<SeriesName>,
) -> Result<Json<Series>, ApiError> {
    let name = Name::typed(&input.name, "name")?;
    sqlx::query_as!(
        Series,
        "UPDATE series SET name = $2, updated_at = $3 WHERE id = $1 RETURNING id, name",
        id.get(),
        name as Name,
        state.clock.now(),
    )
    .fetch_optional(&state.db)
    .await?
    .map(Json)
    .ok_or(ApiError::NotFound)
}

/// A Series and its Editions in reading order.
#[derive(Serialize, ToSchema)]
pub(crate) struct SeriesPage {
    id: Uuid,
    name: String,
    /// By position, then the Editions without one, each in a row of its own.
    rows: Vec<SeriesRow>,
}

/// One tome: the Editions at one Series position.
#[derive(Serialize, ToSchema)]
pub(crate) struct SeriesRow {
    /// The Series position, with at most two decimals.
    position: Option<f64>,
    /// By publication year (unknown last), then title.
    editions: Vec<SeriesEdition>,
}

/// An Edition on a Series page.
#[derive(Serialize, ToSchema)]
pub(crate) struct SeriesEdition {
    edition: Edition,
    /// The position as printed.
    label: Option<String>,
    /// You have it in your Library: owned, borrowed or wishlisted.
    in_my_library: bool,
}

#[derive(Deserialize)]
pub(crate) struct SeriesFilter {
    language: Option<String>,
}

/// Get a Series.
///
/// The Series with every Edition in it, one row per position.
#[utoipa::path(
    get,
    operation_id = "get_series",
    path = "/series/{id}",
    tag = "series",
    params(
        ("id" = Uuid, Path, description = "Series id"),
        ("language" = Option<String>, Query, description = "Only Editions in this 3-letter language"),
    ),
    responses(
        (status = 200, description = "The Series and its Editions", body = SeriesPage),
        (status = 404, description = "No such Series", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid language code", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<SeriesId>,
    Query(filter): Query<SeriesFilter>,
) -> Result<Json<SeriesPage>, ApiError> {
    let language = editions::language(filter.language.as_deref())?.map(Language::into_inner);
    let series = sqlx::query_as!(
        Series,
        "SELECT id, name FROM series WHERE id = $1",
        id.get()
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let placed = memberships::of_series(&state.db, id, user.id, language.as_deref()).await?;
    let all: Vec<Uuid> = placed.iter().map(|p| p.edition).collect();
    let mut editions = editions::by_ids(&mut *state.db.acquire().await?, &all).await?;

    let rows = placed
        .chunk_by(|a, b| a.position.is_some() && a.position == b.position)
        .map(|row| SeriesRow {
            position: row.first().and_then(|m| m.position).map(Position::number),
            editions: row
                .iter()
                .filter_map(|m| {
                    Some(SeriesEdition {
                        edition: editions.remove(&m.edition)?,
                        label: m.label.clone(),
                        in_my_library: m.in_my_library,
                    })
                })
                .collect(),
        })
        .collect();
    Ok(Json(SeriesPage {
        id: series.id,
        name: series.name,
        rows,
    }))
}

/// Where an Edition sits in a Series. It replaces what was there: a field left
/// out or `null` is cleared.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SeriesPlace {
    /// The Series position: 0 to 9999.99, at most two decimals.
    position: Option<f64>,
    /// The position as printed, at most 50 characters.
    label: Option<String>,
}

/// Put an Edition in a Series, or change where it sits.
///
/// Any User may, on any Edition.
#[utoipa::path(
    put,
    operation_id = "set_edition_series",
    path = "/editions/{id}/series/{series_id}",
    tag = "series",
    params(
        ("id" = Uuid, Path, description = "Edition id"),
        ("series_id" = Uuid, Path, description = "Series id"),
    ),
    request_body = SeriesPlace,
    responses(
        (status = 200, description = "The Edition", body = Edition),
        (status = 404, description = "No such Series or Edition", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid position or label", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set_membership(
    user: AuthUser,
    State(state): State<AppState>,
    Path((edition, series)): Path<(EditionId, SeriesId)>,
    Json(input): Json<SeriesPlace>,
) -> Result<Json<Edition>, ApiError> {
    let position = input
        .position
        .map(|p| {
            Position::new(p).ok_or_else(|| {
                ApiError::Validation(
                    "position must be 0 to 9999.99 with at most two decimals".into(),
                )
            })
        })
        .transpose()?;
    let label = input
        .label
        .map(|l| {
            Label::parse(&l).ok_or_else(|| {
                ApiError::Validation(format!(
                    "label must be 1 to {} characters",
                    Label::MAX_CHARS
                ))
            })
        })
        .transpose()?;
    editions::require(&state.db, edition).await?;
    let mut tx = state.db.begin().await?;
    let now = state.clock.now();
    let place = Place { position, label };
    if !memberships::set(&mut tx, edition, series, &place, user.id, now).await? {
        return Err(ApiError::NotFound);
    }
    let stored = editions::stored(&mut tx, edition).await?;
    tx.commit().await?;
    Ok(Json(stored))
}

/// Take an Edition out of a Series.
///
/// Any User may, on any Edition.
#[utoipa::path(
    delete,
    operation_id = "remove_edition_series",
    path = "/editions/{id}/series/{series_id}",
    tag = "series",
    params(
        ("id" = Uuid, Path, description = "Edition id"),
        ("series_id" = Uuid, Path, description = "Series id"),
    ),
    responses(
        (status = 204, description = "The Edition is no longer in the Series"),
        (status = 404, description = "The Edition is not in this Series", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove_membership(
    _user: AuthUser,
    State(state): State<AppState>,
    Path((edition, series)): Path<(EditionId, SeriesId)>,
) -> Result<StatusCode, ApiError> {
    editions::require(&state.db, edition).await?;
    let mut conn = state.db.acquire().await?;
    if !memberships::remove(&mut conn, edition, series).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---- Admin care --------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MergeSeries {
    /// The Series that stays.
    #[schema(value_type = Uuid)]
    into: SeriesId,
}

/// Merge a Series into another (Admin).
///
/// Every Edition in this Series is in `into` instead, at the same position and
/// label; one that was in both keeps its place in `into`. `into` gets the Open
/// Library key if it has none, and this Series is deleted.
#[utoipa::path(
    post,
    operation_id = "merge_series",
    path = "/series/{id}/merge",
    tag = "series",
    params(("id" = Uuid, Path, description = "The Series to merge away")),
    request_body = MergeSeries,
    responses(
        (status = 200, description = "The Series that stays", body = Series),
        (status = 404, description = "No such Series, for either id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "`into` is the Series being merged", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn merge(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<SeriesId>,
    Json(input): Json<MergeSeries>,
) -> Result<Json<Series>, ApiError> {
    let into = input.into;
    if into == id {
        return Err(ApiError::Validation("into must be another Series".into()));
    }
    let now = state.clock.now();
    let mut tx = state.db.begin().await?;
    // Both held until commit, so no membership can join the merged Series and
    // go with it. In id order: two opposite merges cannot deadlock.
    let locked = sqlx::query_scalar!(
        "SELECT id FROM series WHERE id IN ($1, $2) ORDER BY id FOR UPDATE",
        id.get(),
        into.get(),
    )
    .fetch_all(&mut *tx)
    .await?;
    if locked.len() != 2 {
        return Err(ApiError::NotFound);
    }
    memberships::move_all(&mut tx, id, into, now).await?;
    blog::references::repoint(&mut tx, id.get(), into.get()).await?;
    meetings::references::repoint(&mut tx, id.get(), into.get()).await?;
    seed::remember_keys(&mut tx, id, into).await?;
    // Deleted before its key is copied: a key belongs to one Series at a time.
    let key = sqlx::query_scalar!(
        "DELETE FROM series WHERE id = $1 RETURNING ol_series_key",
        id.get()
    )
    .fetch_one(&mut *tx)
    .await?;
    let survivor = sqlx::query_as!(
        Series,
        "UPDATE series SET ol_series_key = COALESCE(ol_series_key, $2), updated_at = $3
         WHERE id = $1 RETURNING id, name",
        into.get(),
        key,
        now,
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(survivor))
}

/// Delete a Series (Admin).
///
/// Its memberships go with it; every Edition stays.
#[utoipa::path(
    delete,
    operation_id = "delete_series",
    path = "/series/{id}",
    tag = "series",
    params(("id" = Uuid, Path, description = "Series id")),
    responses(
        (status = 204, description = "The Series is gone"),
        (status = 404, description = "No such Series", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<SeriesId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.db.begin().await?;
    sqlx::query!("SELECT id FROM series WHERE id = $1 FOR UPDATE", id.get())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;
    // Before the cascade takes their References.
    blog::references::lock_posts(&mut tx, id.get()).await?;
    meetings::references::lock_meetings(&mut tx, id.get()).await?;
    sqlx::query!("DELETE FROM series WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
