//! The stats of one Library: counted on every read from its owner's history,
//! per year or all time.

use std::collections::HashMap;

use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    Period, StatsQuery, Subject,
    goals::{self, GoalUnit},
    loans_given, own_units,
    pages::{self, Gain},
};
use crate::{
    auth::AuthUser,
    day::Day,
    editions::Format,
    error::{ApiError, Problem},
    extract::{Json, Path, Query},
    ids::LibraryId,
    items::Outcome,
    readings::history::{self, Ended, History},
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
    /// Ebook chapters read: the chapters each Reading got past, and the rest of
    /// an ebook on the day it is finished. Where the Edition has a page count, this
    /// reading is in `pages_read` too.
    chapters_read: i64,
    /// Minutes of audiobook listened to, at 1x speed, counted the same way.
    minutes_listened: i64,
    /// Abandoned Readings, never counted as finished.
    abandoned: i64,
    /// Finished Readings whose Edition has no page count.
    finished_without_page_count: i64,
    /// Finished Readings of an ebook whose Edition has no chapter count.
    finished_without_chapter_count: i64,
    /// Finished Readings of an audiobook whose Edition has no duration.
    finished_without_duration: i64,
    /// Loans to another User still named on them, returned or not, by the day
    /// each started, or was recorded when it has none.
    loans_given: i64,
    /// The 12 months of the year; null for all time.
    months: Option<Vec<MonthStats>>,
    /// The year's Reading goal; null for all time or when the year has none.
    goal: Option<YearGoal>,
    /// The finished books by Format: always the three of them.
    formats: Vec<FormatCount>,
    /// The ten Tags most found on the books finished, most first, spoiler
    /// Tags included.
    top_tags: Vec<TagCount>,
    /// The average rating of the books finished, each once, to one decimal;
    /// null when none is rated.
    average_rating: Option<f64>,
    /// The years with any Reading, Progress entry or ended Sitting, oldest
    /// first, whatever year is asked for.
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

/// The finished and abandoned Readings of a period, added up.
struct Counts {
    books_finished: i64,
    abandoned: i64,
    finished_without_page_count: i64,
    finished_without_chapter_count: i64,
    finished_without_duration: i64,
    /// The day of each book finished, oldest first, where it is known.
    finishes: Vec<(Date, i64)>,
    months: [i64; 12],
    formats: [FormatCount; Format::ALL.len()],
}

fn counts(ended: &[Ended]) -> Counts {
    let mut counts = Counts {
        books_finished: 0,
        abandoned: 0,
        finished_without_page_count: 0,
        finished_without_chapter_count: 0,
        finished_without_duration: 0,
        finishes: Vec::new(),
        months: [0; 12],
        formats: Format::ALL.map(|format| FormatCount {
            format,
            books_finished: 0,
        }),
    };
    for reading in ended {
        if reading.outcome == Outcome::Abandoned {
            counts.abandoned += 1;
            continue;
        }
        counts.books_finished += 1;
        if reading.length.page_count.is_none() {
            counts.finished_without_page_count += 1;
        }
        match reading.format {
            Format::Ebook if reading.length.chapter_count.is_none() => {
                counts.finished_without_chapter_count += 1;
            }
            Format::Audio if reading.length.duration_minutes.is_none() => {
                counts.finished_without_duration += 1;
            }
            _ => {}
        }
        if let Some(on) = reading.on {
            counts.finishes.push((on, 1));
            if let Some(month) = counts.months.get_mut(month_index(on)) {
                *month += 1;
            }
        }
        for format in &mut counts.formats {
            if format.format == reading.format {
                format.books_finished += 1;
            }
        }
    }
    counts
}

/// Where `day` falls among the 12 monthly rows.
fn month_index(day: Date) -> usize {
    usize::from(u8::from(day.month()) - 1)
}

/// The year's goal, if it has one, with how far the books finished or the
/// pages read that year got, up to `today` as Badges count them.
async fn year_goal(
    db: &PgPool,
    subject: Subject,
    year: i32,
    today: Date,
    finishes: &[(Date, i64)],
    gains: &[Gain],
) -> Result<Option<YearGoal>, ApiError> {
    let Some(goal) = goals::of_year(db, subject.owner, year).await? else {
        return Ok(None);
    };
    let finishes: Vec<_> = finishes
        .iter()
        .filter(|(on, _)| *on <= today)
        .copied()
        .collect();
    let gains: Vec<_> = gains
        .iter()
        .filter(|gain| gain.on <= today)
        .cloned()
        .collect();
    let tally = goal.tally(&finishes, &gains);
    Ok(Some(YearGoal {
        unit: goal.unit,
        target: goal.target,
        progress: tally.made,
        reached_on: tally.reached_on.map(Day),
    }))
}

/// Each Tag counts a Library Item once, however often it was read.
async fn top_tags(
    db: &PgPool,
    subject: Subject,
    finished: &[Uuid],
) -> Result<Vec<TagCount>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT t.id, count(*) AS "books!"
           FROM library_items i
           JOIN item_tags it ON it.library_item_id = i.id
           JOIN tags t ON t.id = it.tag_id
           WHERE i.user_id = $1 AND i.id = ANY($2)
           GROUP BY t.id
           ORDER BY count(*) DESC, t.name, t.id
           LIMIT $3"#,
        subject.owner.get(),
        finished,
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

/// The average rating of the books finished, to one decimal. The rating sits on
/// the Library Item, so a re-read does not count it twice.
fn average_rating(finished: &[Ended]) -> Option<f64> {
    let rated: HashMap<Uuid, i16> = finished
        .iter()
        .filter_map(|reading| Some((reading.item, reading.rating?)))
        .collect();
    let count = u32::try_from(rated.len()).ok().filter(|count| *count > 0)?;
    let sum: u32 = rated.values().map(|r| u32::from(r.unsigned_abs())).sum();
    // In whole tenths, halves up, so no float rounding decides the digit.
    Some(f64::from((sum * 20 + count) / (count * 2)) / 10.0)
}

/// The years holding an activity day, future ones included.
fn active_years(history: &History) -> Vec<i32> {
    let mut years: Vec<i32> = history
        .activity_days()
        .into_iter()
        .map(Date::year)
        .collect();
    years.dedup();
    years
}

async fn stats(
    db: &PgPool,
    subject: Subject,
    period: Period,
    today: Date,
) -> Result<Json<LibraryStats>, ApiError> {
    let history = history::of(db, subject.owner).await?;
    let mut ended: Vec<Ended> = history.ended().collect();
    ended.retain(|reading| period.holds_ended(reading.on));
    let counts = counts(&ended);
    ended.retain(|reading| reading.outcome == Outcome::Finished);
    let finished: Vec<Uuid> = ended.iter().map(|reading| reading.item).collect();
    let mut gains = pages::gains(&history);
    gains.retain(|gain| period.holds(gain.on));
    let mut monthly_pages = [0; 12];
    for gain in &gains {
        if let Some(month) = monthly_pages.get_mut(month_index(gain.on)) {
            *month += gain.pages;
        }
    }
    let undated_pages = if period.holds_ended(None) {
        pages::undated(&history)
    } else {
        0
    };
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
        Some(year) => year_goal(db, subject, year, today, &counts.finishes, &gains).await?,
        None => None,
    };
    Ok(Json(LibraryStats {
        year: period.year,
        books_finished: counts.books_finished,
        pages_read: gains.iter().map(|gain| gain.pages).sum::<i64>() + undated_pages,
        chapters_read: own_units::chapters_read(&history, period),
        minutes_listened: own_units::minutes_listened(&history, period),
        abandoned: counts.abandoned,
        finished_without_page_count: counts.finished_without_page_count,
        finished_without_chapter_count: counts.finished_without_chapter_count,
        finished_without_duration: counts.finished_without_duration,
        loans_given: given.len().try_into().map_err(anyhow::Error::from)?,
        months,
        goal,
        formats: counts.formats.into(),
        top_tags: top_tags(db, subject, &finished).await?,
        average_rating: average_rating(&ended),
        active_years: active_years(&history),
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
    let today = state.clock.today_in_paris();
    stats(&state.db, Subject::own(user.id), period, today).await
}

/// Get a Library's stats.
///
/// What its owner read and lent in a year, or over all time when none is
/// asked for.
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
        (status = 404, description = "No such Library", body = Problem, content_type = "application/problem+json"),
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
    let today = state.clock.today_in_paris();
    stats(&state.db, subject, period, today).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editions::Length;
    use time::macros::date;

    fn rated(item: u128, rating: Option<i16>) -> Ended {
        Ended {
            on: Some(date!(2026 - 01 - 01)),
            outcome: Outcome::Finished,
            reading: Uuid::nil(),
            item: Uuid::from_u128(item),
            rating,
            edition: Uuid::nil(),
            format: Format::ALL[0],
            length: Length {
                page_count: None,
                chapter_count: None,
                duration_minutes: None,
            },
        }
    }

    #[test]
    fn the_average_rating_counts_each_item_once_and_rounds_halves_up() {
        let read = [(1, 2), (2, 2), (3, 2), (4, 3), (4, 3)].map(|(i, r)| rated(i, Some(r)));
        assert_eq!(average_rating(&read), Some(2.3));
        assert_eq!(average_rating(&[rated(1, None)]), None);
    }
}
