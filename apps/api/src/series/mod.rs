//! Series: named, ordered sets of Editions, shared by all Users and curated by
//! them. [`memberships`] owns which Editions are in one.

pub(crate) mod memberships;
pub(crate) mod seed;

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    editions::{self, Edition},
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{EditionId, SeriesId},
    state::AppState,
};

use memberships::{Label, Position};

#[derive(Serialize, ToSchema)]
pub(crate) struct Series {
    id: Uuid,
    name: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewSeries {
    name: String,
}

/// Create a Series.
///
/// Any User may, and the name need not be new: two Series may share one.
#[utoipa::path(
    post,
    operation_id = "create_series",
    path = "/series",
    tag = "series",
    request_body = NewSeries,
    responses(
        (status = 201, description = "The new Series", body = Series),
        (status = 422, description = "Blank name", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(input): Json<NewSeries>,
) -> Result<(StatusCode, Json<Series>), ApiError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::Validation("name must not be blank".into()));
    }
    let id = SeriesId::new().get();
    sqlx::query!(
        "INSERT INTO series (id, name, created_at, updated_at) VALUES ($1, $2, $3, $3)",
        id,
        name,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(Series { id, name })))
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
/// Any User may do this on a shared Edition; on a manual Edition only its
/// creator may.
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
        (status = 404, description = "No such Series or Edition, or another User's manual Edition", body = Problem, content_type = "application/problem+json"),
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
    editions::require_visible(&state.db, user.id, edition).await?;
    let mut tx = state.db.begin().await?;
    let now = state.clock.now();
    let label = label.as_ref();
    if !memberships::set(&mut tx, edition, series, position, label, user.id, now).await? {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(Json(editions::stored(&state.db, edition.get()).await?))
}

/// Take an Edition out of a Series.
///
/// Any User may do this on a shared Edition; on a manual Edition only its
/// creator may.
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
        (status = 404, description = "The Edition is not in this Series, or it is another User's manual Edition", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove_membership(
    user: AuthUser,
    State(state): State<AppState>,
    Path((edition, series)): Path<(EditionId, SeriesId)>,
) -> Result<StatusCode, ApiError> {
    editions::require_visible(&state.db, user.id, edition).await?;
    let mut conn = state.db.acquire().await?;
    if !memberships::remove(&mut conn, edition, series).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
