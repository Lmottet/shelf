//! The Reading goal routes. Nothing reads a goal back on its own: a year's
//! stats show it.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use crate::{
    auth::AuthUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::UserId,
    state::AppState,
};

/// What a Reading goal counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum GoalUnit {
    /// Books finished.
    Books,
    /// Pages read.
    Pages,
}

impl GoalUnit {
    fn max_target(self) -> i32 {
        match self {
            Self::Books => 10_000,
            Self::Pages => 10_000_000,
        }
    }
}

fn check_year(year: i32) -> Result<(), ApiError> {
    if (1..=9999).contains(&year) {
        return Ok(());
    }
    Err(ApiError::Validation(
        "year must be between 1 and 9999".into(),
    ))
}

fn check_target(unit: GoalUnit, target: i32) -> Result<(), ApiError> {
    let max = unit.max_target();
    if (1..=max).contains(&target) {
        return Ok(());
    }
    let counted = match unit {
        GoalUnit::Books => "books",
        GoalUnit::Pages => "pages",
    };
    Err(ApiError::Validation(format!(
        "target must be between 1 and {max} {counted}"
    )))
}

/// The unit and target of `owner`'s goal for `year`, if they set one.
pub(super) async fn of_year(
    db: &PgPool,
    owner: UserId,
    year: i32,
) -> Result<Option<(GoalUnit, i32)>, sqlx::Error> {
    let goal = sqlx::query!(
        r#"SELECT unit AS "unit: GoalUnit", target
           FROM reading_goals
           WHERE user_id = $1 AND year = $2"#,
        owner.get(),
        year,
    )
    .fetch_optional(db)
    .await?;
    Ok(goal.map(|g| (g.unit, g.target)))
}

/// A Reading goal for one calendar year.
#[derive(Serialize, ToSchema)]
pub(crate) struct ReadingGoal {
    year: i32,
    unit: GoalUnit,
    target: i32,
}

/// The goal to set. It replaces the year's goal whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetReadingGoal {
    unit: GoalUnit,
    /// At least 1, and at most 10000 books or 10000000 pages.
    target: i32,
}

/// Set your Reading goal for a year.
///
/// Creates the goal or replaces it, for any calendar year, past ones included.
#[utoipa::path(
    put,
    path = "/me/reading-goals/{year}",
    operation_id = "set_reading_goal",
    tag = "stats",
    params(("year" = i32, Path, description = "Calendar year, 1 to 9999")),
    request_body = SetReadingGoal,
    responses(
        (status = 200, description = "The goal as it now stands", body = ReadingGoal),
        (status = 422, description = "Year or target out of range, or an unknown unit or field", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn set(
    user: AuthUser,
    State(state): State<AppState>,
    Path(year): Path<i32>,
    Json(SetReadingGoal { unit, target }): Json<SetReadingGoal>,
) -> Result<Json<ReadingGoal>, ApiError> {
    check_year(year)?;
    check_target(unit, target)?;
    sqlx::query!(
        "INSERT INTO reading_goals (user_id, year, unit, target, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)
         ON CONFLICT (user_id, year)
         DO UPDATE SET unit = $3, target = $4, updated_at = $5",
        user.id.get(),
        year,
        unit as GoalUnit,
        target,
        state.clock.now(),
    )
    .execute(&state.db)
    .await?;
    Ok(Json(ReadingGoal { year, unit, target }))
}

/// Remove your Reading goal for a year.
///
/// Succeeds whether or not the year had one.
#[utoipa::path(
    delete,
    path = "/me/reading-goals/{year}",
    operation_id = "remove_reading_goal",
    tag = "stats",
    params(("year" = i32, Path, description = "Calendar year, 1 to 9999")),
    responses(
        (status = 204, description = "The year has no goal"),
        (status = 422, description = "Year out of range", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn remove(
    user: AuthUser,
    State(state): State<AppState>,
    Path(year): Path<i32>,
) -> Result<StatusCode, ApiError> {
    check_year(year)?;
    sqlx::query!(
        "DELETE FROM reading_goals WHERE user_id = $1 AND year = $2",
        user.id.get(),
        year,
    )
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
