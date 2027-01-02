//! The Reading goal routes. Nothing reads a goal back on its own: a year's
//! stats show it.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::Date;
use utoipa::ToSchema;

use super::{
    check_year,
    pages::{self, Gain},
};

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
            Self::Books => crate::limits::GOAL_BOOKS,
            Self::Pages => crate::limits::GOAL_PAGES,
        }
    }
}

fn check_target(unit: GoalUnit, target: i64) -> Result<i32, ApiError> {
    let max = unit.max_target();
    if let Ok(target) = i32::try_from(target)
        && (1..=max).contains(&target)
    {
        return Ok(target);
    }
    let counted = match unit {
        GoalUnit::Books => "books",
        GoalUnit::Pages => "pages",
    };
    Err(ApiError::Validation(format!(
        "target must be between 1 and {max} {counted}"
    )))
}

/// A Reading goal for one calendar year.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub(crate) struct ReadingGoal {
    pub(super) year: i32,
    pub(super) unit: GoalUnit,
    pub(super) target: i32,
}

/// `owner`'s goal for `year`, if they set one.
pub(super) async fn of_year(
    db: &PgPool,
    owner: UserId,
    year: i32,
) -> Result<Option<ReadingGoal>, sqlx::Error> {
    sqlx::query_as!(
        ReadingGoal,
        r#"SELECT year, unit AS "unit: GoalUnit", target
           FROM reading_goals
           WHERE user_id = $1 AND year = $2"#,
        owner.get(),
        year,
    )
    .fetch_optional(db)
    .await
}

/// Every goal `owner` ever set, oldest year first.
pub(super) async fn all(db: &PgPool, owner: UserId) -> Result<Vec<ReadingGoal>, sqlx::Error> {
    sqlx::query_as!(
        ReadingGoal,
        r#"SELECT year, unit AS "unit: GoalUnit", target
           FROM reading_goals
           WHERE user_id = $1
           ORDER BY year"#,
        owner.get(),
    )
    .fetch_all(db)
    .await
}

/// How far a year got toward its goal.
pub(super) struct GoalTally {
    /// Books finished or pages read in the year, by the unit.
    pub(super) made: i64,
    /// The day that first reached the target.
    pub(super) reached_on: Option<Date>,
}

impl ReadingGoal {
    /// The one counting rule of a goal, for stats and Badges alike.
    /// `finishes` (books finished per day) and `gains` are oldest first; only
    /// those of the goal's year count.
    pub(super) fn tally(self, finishes: &[(Date, i64)], gains: &[Gain]) -> GoalTally {
        let daily: Vec<(Date, i64)> = match self.unit {
            GoalUnit::Books => finishes.to_vec(),
            GoalUnit::Pages => gains.iter().map(|g| (g.on, g.pages)).collect(),
        };
        let daily = daily.into_iter().filter(|(day, _)| day.year() == self.year);
        GoalTally {
            made: daily.clone().map(|(_, amount)| amount).sum(),
            reached_on: pages::day_reaching(daily, self.target.into()),
        }
    }
}

/// The goal to set. It replaces the year's goal whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetReadingGoal {
    unit: GoalUnit,
    /// At least 1, and at most 10000 books or 10000000 pages.
    // Read wider than `i32` so that a huge one is refused with the bounds too.
    #[schema(value_type = i32)]
    target: i64,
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
    Path(year): Path<i64>,
    Json(SetReadingGoal { unit, target }): Json<SetReadingGoal>,
) -> Result<Json<ReadingGoal>, ApiError> {
    let year = check_year(year)?;
    let target = check_target(unit, target)?;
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
    Path(year): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let year = check_year(year)?;
    sqlx::query!(
        "DELETE FROM reading_goals WHERE user_id = $1 AND year = $2",
        user.id.get(),
        year,
    )
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
