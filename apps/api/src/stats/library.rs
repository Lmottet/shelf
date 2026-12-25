//! The stats of one Library: counted on every read from its owner's history,
//! per year or all time.

use axum::extract::State;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::{Date, Month};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    Subject, check_year,
    goals::{self, GoalUnit},
    loans_given,
    pages::{self, Gain},
    streak,
};
use crate::{
    auth::AuthUser,
    day::Day,
    editions::Format,
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
    ids::LibraryId,
    readings::Outcome,
    state::AppState,
    tags::{self, Tag},
};

const TOP_TAGS: i64 = 10;

/// What a Library's owner read and lent in one year, or over all time.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryStats {
    /// The year asked for; null for all time.
    year: Option<i32>,
    /// Finished Readings, re-reads and Wishlist items included.
    books_finished: i64,
    /// Pages gained: what each Progress entry goes past the furthest point of
    /// its Reading, and the rest of the book on the day it is finished, against
    /// the Edition's current page count.
    pages_read: i64,
    /// Abandoned Readings, never counted as finished.
    abandoned: i64,
    /// Finished Readings whose Edition has no page count.
    finished_without_page_count: i64,
    /// Loans to another User still named on them, returned or not, by the day
    /// each started, or was recorded when it has none.
    loans_given: i64,
    /// The 12 months of the year; null for all time.
    months: Option<Vec<MonthStats>>,
    /// The year's Reading goal; null for all time or when the year has none.
    goal: Option<YearGoal>,
    /// The finished books by Format: always the three of them.
    formats: Vec<FormatCount>,
    /// The ten Tags most found on the books finished, most first. Spoiler
    /// Tags are only there for the owner.
    top_tags: Vec<TagCount>,
    /// The average rating of the books finished, each once, to one decimal;
    /// null when none is rated.
    average_rating: Option<f64>,
    /// The years with any Reading or Progress entry, oldest first, whatever
    /// year is asked for.
    active_years: Vec<i32>,
}

#[derive(Clone, Serialize, ToSchema)]
pub(crate) struct MonthStats {
    /// 1 to 12.
    month: u8,
    books_finished: i64,
    pages_read: i64,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct FormatCount {
    format: Format,
    books_finished: i64,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TagCount {
    tag: Tag,
    /// The finished books carrying it, each counted once.
    books: i64,
}

/// A year's Reading goal and how far the year got.
#[derive(Serialize, ToSchema)]
pub(crate) struct YearGoal {
    unit: GoalUnit,
    target: i32,
    /// Books finished or pages read in the year, by the unit.
    progress: i64,
    /// The day progress first reached the target; null until it does.
    #[schema(value_type = Option<String>, format = Date)]
    reached_on: Option<Day>,
}

#[derive(Deserialize)]
pub(crate) struct StatsQuery {
    year: Option<i64>,
}

/// The dates stats are asked for: one calendar year, or all of them.
#[derive(Clone, Copy)]
struct Period {
    year: Option<i32>,
    from: Option<Date>,
    to: Option<Date>,
}

impl Period {
    fn holds(&self, day: Date) -> bool {
        self.from.is_none_or(|from| from <= day) && self.to.is_none_or(|to| day <= to)
    }

    fn of(asked: Option<i64>) -> Result<Self, ApiError> {
        let Some(asked) = asked else {
            return Ok(Self {
                year: None,
                from: None,
                to: None,
            });
        };
        let year = check_year(asked)?;
        let day = |month, day| {
            Date::from_calendar_date(year, month, day).map_err(|e| ApiError::Internal(e.into()))
        };
        Ok(Self {
            year: Some(year),
            from: Some(day(Month::January, 1)?),
            to: Some(day(Month::December, 31)?),
        })
    }
}

/// The finished and abandoned Readings of a period, added up.
struct Counts {
    books_finished: i64,
    abandoned: i64,
    finished_without_page_count: i64,
    /// Books finished on each day that has any, oldest first.
    finishes: Vec<(Date, i64)>,
    months: [i64; 12],
    formats: [FormatCount; Format::ALL.len()],
}

async fn counts(db: &PgPool, subject: Subject, period: Period) -> Result<Counts, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT r.finished_on AS "finished_on!",
                  e.page_count IS NULL AS "without_page_count!",
                  e.format AS "format: Format",
                  r.outcome AS "outcome!: Outcome",
                  count(*) AS "readings!"
           FROM readings r
           JOIN library_items i ON i.id = r.library_item_id
           JOIN editions e ON e.id = i.edition_id
           WHERE i.user_id = $1
             AND r.finished_on IS NOT NULL
             AND ($2::date IS NULL OR r.finished_on >= $2)
             AND ($3::date IS NULL OR r.finished_on <= $3)
           GROUP BY 1, 2, 3, 4
           ORDER BY 1"#,
        subject.owner.get(),
        period.from,
        period.to,
    )
    .fetch_all(db)
    .await?;
    let mut counts = Counts {
        books_finished: 0,
        abandoned: 0,
        finished_without_page_count: 0,
        finishes: Vec::new(),
        months: [0; 12],
        formats: Format::ALL.map(|format| FormatCount {
            format,
            books_finished: 0,
        }),
    };
    for row in rows {
        if row.outcome == Outcome::Abandoned {
            counts.abandoned += row.readings;
            continue;
        }
        counts.books_finished += row.readings;
        if row.without_page_count {
            counts.finished_without_page_count += row.readings;
        }
        counts.finishes.push((row.finished_on, row.readings));
        if let Some(month) = counts.months.get_mut(month_index(row.finished_on)) {
            *month += row.readings;
        }
        for format in &mut counts.formats {
            if format.format == row.format {
                format.books_finished += row.readings;
            }
        }
    }
    Ok(counts)
}

/// Where `day` falls among the 12 monthly rows.
fn month_index(day: Date) -> usize {
    usize::from(u8::from(day.month()) - 1)
}

/// The year's goal, if it has one, with how far the books finished or the
/// pages read that year got.
async fn year_goal(
    db: &PgPool,
    subject: Subject,
    year: i32,
    finishes: &[(Date, i64)],
    gains: &[Gain],
) -> Result<Option<YearGoal>, ApiError> {
    let Some(goal) = goals::of_year(db, subject.owner, year).await? else {
        return Ok(None);
    };
    let tally = goal.tally(finishes, gains);
    Ok(Some(YearGoal {
        unit: goal.unit,
        target: goal.target,
        progress: tally.made,
        reached_on: tally.reached_on.map(Day),
    }))
}

/// `$kind!` of a query over the Library Items `i` finished in the period
/// `$2` to `$3` (null: unbounded), with that condition between `$before` and
/// `$after`.
macro_rules! finished_items_query {
    ($kind:ident, $before:tt, $after:tt $(, $arg:expr)* $(,)?) => {
        sqlx::$kind!(
            $before
                + r#" EXISTS (
                    SELECT 1 FROM readings r
                    WHERE r.library_item_id = i.id AND r.outcome = 'finished'
                      AND ($2::date IS NULL OR r.finished_on >= $2)
                      AND ($3::date IS NULL OR r.finished_on <= $3)) "#
                + $after,
            $($arg),*
        )
    };
}

/// Each Tag counts a Library Item once, however often it was read. Spoiler
/// Tags are left out before the cut unless the owner is asking.
async fn top_tags(
    db: &PgPool,
    subject: Subject,
    period: Period,
) -> Result<Vec<TagCount>, ApiError> {
    let rows = finished_items_query!(
        query,
        r#"SELECT t.id, count(*) AS "books!"
           FROM library_items i
           JOIN item_tags it ON it.library_item_id = i.id
           JOIN tags t ON t.id = it.tag_id
           WHERE i.user_id = $1
             AND ($4 OR NOT t.is_spoiler)
             AND"#,
        "GROUP BY t.id
         ORDER BY count(*) DESC, t.name, t.id
         LIMIT $5",
        subject.owner.get(),
        period.from,
        period.to,
        subject.viewer_is_owner,
        TOP_TAGS,
    )
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut tags = tags::by_ids(&mut *db.acquire().await?, &ids).await?;
    // A Tag deleted between the two reads is simply gone.
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(TagCount {
                tag: tags.remove(&r.id)?,
                books: r.books,
            })
        })
        .collect())
}

/// The rating sits on the Library Item, so a re-read does not count it twice.
async fn average_rating(
    db: &PgPool,
    subject: Subject,
    period: Period,
) -> Result<Option<f64>, ApiError> {
    Ok(finished_items_query!(
        query_scalar,
        r#"SELECT round(avg(i.rating), 1)::float8 AS average
           FROM library_items i
           WHERE i.user_id = $1 AND"#,
        "",
        subject.owner.get(),
        period.from,
        period.to,
    )
    .fetch_one(db)
    .await?)
}

/// The years holding an activity day, future ones included.
async fn active_years(db: &PgPool, subject: Subject) -> Result<Vec<i32>, sqlx::Error> {
    let days = streak::activity_days(db, subject.owner).await?;
    let mut years: Vec<i32> = days.into_iter().map(Date::year).collect();
    years.dedup();
    Ok(years)
}

async fn stats(
    db: &PgPool,
    subject: Subject,
    period: Period,
) -> Result<Json<LibraryStats>, ApiError> {
    let counts = counts(db, subject, period).await?;
    let mut gains = pages::gains(db, subject.owner).await?;
    gains.retain(|gain| period.holds(gain.on));
    let mut monthly_pages = [0; 12];
    for gain in &gains {
        if let Some(month) = monthly_pages.get_mut(month_index(gain.on)) {
            *month += gain.pages;
        }
    }
    let months = period.year.map(|_| {
        (1..=12)
            .zip(counts.months)
            .zip(monthly_pages)
            .map(|((month, books_finished), pages_read)| MonthStats {
                month,
                books_finished,
                pages_read,
            })
            .collect()
    });
    let mut given = loans_given::days(db, subject.owner).await?;
    given.retain(|day| period.holds(*day));
    let goal = match period.year {
        Some(year) => year_goal(db, subject, year, &counts.finishes, &gains).await?,
        None => None,
    };
    Ok(Json(LibraryStats {
        year: period.year,
        books_finished: counts.books_finished,
        pages_read: gains.iter().map(|gain| gain.pages).sum(),
        abandoned: counts.abandoned,
        finished_without_page_count: counts.finished_without_page_count,
        loans_given: given.len().try_into().map_err(anyhow::Error::from)?,
        months,
        goal,
        formats: counts.formats.into(),
        top_tags: top_tags(db, subject, period).await?,
        average_rating: average_rating(db, subject, period).await?,
        active_years: active_years(db, subject).await?,
    }))
}

/// Get your Library's stats.
///
/// What you read and lent in a year, or over all time when none is asked for.
#[utoipa::path(
    get,
    operation_id = "get_own_library_stats",
    path = "/me/library/stats",
    tag = "stats",
    params(("year" = Option<i32>, Query, description = "A year, 1 to 9999; all time when left out")),
    responses(
        (status = 200, description = "Your Library's stats", body = LibraryStats),
        (status = 422, description = "The year is not 1 to 9999", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_own(
    user: AuthUser,
    State(state): State<AppState>,
    Query(query): Query<StatsQuery>,
) -> Result<Json<LibraryStats>, ApiError> {
    let period = Period::of(query.year)?;
    stats(&state.db, Subject::own(user.id), period).await
}

/// Get a Library's stats.
///
/// What its owner read and lent in a year, or over all time when none is
/// asked for.
/// The Library must be visible or your own.
#[utoipa::path(
    get,
    operation_id = "get_library_stats",
    path = "/libraries/{id}/stats",
    tag = "stats",
    params(
        ("id" = Uuid, Path, description = "Library id"),
        ("year" = Option<i32>, Query, description = "A year, 1 to 9999; all time when left out"),
    ),
    responses(
        (status = 200, description = "The Library's stats", body = LibraryStats),
        (status = 404, description = "No such Library, or it is private", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The year is not 1 to 9999", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_of_library(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
    Query(query): Query<StatsQuery>,
) -> Result<Json<LibraryStats>, ApiError> {
    let period = Period::of(query.year)?;
    let subject = Subject::of_library(&state.db, user.id, id).await?;
    stats(&state.db, subject, period).await
}
