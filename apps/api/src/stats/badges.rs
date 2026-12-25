//! The Badges routes: the Streak, and the Badges with the day each was earned.
//! Nothing is stored: both are worked out from the history on every read.

use std::collections::HashSet;

use axum::extract::State;
use serde::Serialize;
use sqlx::PgPool;
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    Subject,
    goals::{self, ReadingGoal},
    loans_given,
    pages::{self, Gain},
    streak::{self, Streak},
};
use crate::{
    auth::AuthUser,
    clock,
    day::Day,
    editions::Format,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::{LibraryId, UserId},
    state::AppState,
};

/// Which Badge it is. Their order here is the one Badges of one day come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
pub(crate) enum BadgeKey {
    #[serde(rename = "books_finished_1")]
    BooksFinished1,
    #[serde(rename = "books_finished_10")]
    BooksFinished10,
    #[serde(rename = "books_finished_25")]
    BooksFinished25,
    #[serde(rename = "books_finished_50")]
    BooksFinished50,
    #[serde(rename = "books_finished_100")]
    BooksFinished100,
    #[serde(rename = "books_finished_250")]
    BooksFinished250,
    #[serde(rename = "books_finished_500")]
    BooksFinished500,
    #[serde(rename = "streak_7")]
    Streak7,
    #[serde(rename = "streak_30")]
    Streak30,
    #[serde(rename = "streak_100")]
    Streak100,
    #[serde(rename = "streak_365")]
    Streak365,
    #[serde(rename = "reading_goal_reached")]
    ReadingGoalReached,
    #[serde(rename = "all_formats")]
    AllFormats,
    #[serde(rename = "long_book")]
    LongBook,
    #[serde(rename = "first_reread")]
    FirstReread,
    #[serde(rename = "first_quote")]
    FirstQuote,
    #[serde(rename = "pages_10000")]
    Pages10000,
    #[serde(rename = "pages_50000")]
    Pages50000,
    #[serde(rename = "loans_given_5")]
    LoansGiven5,
}

const BOOKS: [(BadgeKey, usize); 7] = [
    (BadgeKey::BooksFinished1, 1),
    (BadgeKey::BooksFinished10, 10),
    (BadgeKey::BooksFinished25, 25),
    (BadgeKey::BooksFinished50, 50),
    (BadgeKey::BooksFinished100, 100),
    (BadgeKey::BooksFinished250, 250),
    (BadgeKey::BooksFinished500, 500),
];
const STREAKS: [(BadgeKey, usize); 4] = [
    (BadgeKey::Streak7, 7),
    (BadgeKey::Streak30, 30),
    (BadgeKey::Streak100, 100),
    (BadgeKey::Streak365, 365),
];
const PAGES: [(BadgeKey, i64); 2] = [
    (BadgeKey::Pages10000, 10_000),
    (BadgeKey::Pages50000, 50_000),
];
/// The page count from which a book is long.
const LONG_BOOK_PAGES: i32 = 800;
/// The Loans given that earn the lender Badge.
const LENDER_LOANS: usize = 5;

/// A Badge the owner has earned.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct Badge {
    key: BadgeKey,
    #[schema(value_type = String, format = Date)]
    earned_on: Day,
    /// The goal's year, on `reading_goal_reached`; null on every other key.
    year: Option<i32>,
}

impl Badge {
    fn new(key: BadgeKey, earned_on: Date) -> Self {
        Self {
            key,
            earned_on: Day(earned_on),
            year: None,
        }
    }
}

/// One finished Reading.
struct Finish {
    on: Date,
    /// The Library Item read.
    item: Uuid,
    /// The Edition's, as it is now.
    format: Format,
    page_count: Option<i32>,
}

/// What Badges are earned from. Nothing in it is dated after today.
#[derive(Default)]
struct BadgeHistory {
    /// By finish date, then in the order they were recorded.
    finishes: Vec<Finish>,
    /// Oldest day first.
    gains: Vec<Gain>,
    /// Activity days, ascending and each once.
    days: Vec<Date>,
    /// The day of the first Quote.
    first_quote: Option<Date>,
    goals: Vec<ReadingGoal>,
    /// The day of each Loan given, oldest first.
    loans_given: Vec<Date>,
}

/// The Badges `history` earns, oldest first.
fn earned(history: &BadgeHistory) -> Vec<Badge> {
    let finishes = &history.finishes;
    let mut badges = Vec::new();
    let mut add = |key, on: Option<Date>| badges.extend(on.map(|on| Badge::new(key, on)));

    for (key, nth) in BOOKS {
        add(key, finishes.get(nth - 1).map(|f| f.on));
    }
    for (key, length) in STREAKS {
        add(key, streak::first_reaching(&history.days, length));
    }

    let mut formats = Vec::with_capacity(Format::ALL.len());
    let all_formats = finishes.iter().find(|f| {
        if !formats.contains(&f.format) {
            formats.push(f.format);
        }
        formats.len() == Format::ALL.len()
    });
    add(BadgeKey::AllFormats, all_formats.map(|f| f.on));
    let long = finishes
        .iter()
        .find(|f| f.page_count.is_some_and(|p| p >= LONG_BOOK_PAGES));
    add(BadgeKey::LongBook, long.map(|f| f.on));
    let mut read = HashSet::new();
    let reread = finishes.iter().find(|f| !read.insert(f.item));
    add(BadgeKey::FirstReread, reread.map(|f| f.on));
    add(BadgeKey::FirstQuote, history.first_quote);
    let fifth = history.loans_given.get(LENDER_LOANS - 1);
    add(BadgeKey::LoansGiven5, fifth.copied());
    for (key, target) in PAGES {
        let daily = history.gains.iter().map(|g| (g.on, g.pages));
        add(key, pages::day_reaching(daily, target));
    }

    let finish_days: Vec<(Date, i64)> = finishes.iter().map(|f| (f.on, 1)).collect();
    badges.extend(history.goals.iter().filter_map(|goal| {
        let reached_on = goal.tally(&finish_days, &history.gains).reached_on?;
        Some(Badge {
            year: Some(goal.year),
            ..Badge::new(BadgeKey::ReadingGoalReached, reached_on)
        })
    }));

    badges.sort_by_key(|badge| (badge.earned_on.0, badge.key));
    badges
}

/// `owner`'s finished Readings.
async fn finishes(db: &PgPool, owner: UserId) -> Result<Vec<Finish>, sqlx::Error> {
    sqlx::query_as!(
        Finish,
        r#"SELECT r.finished_on AS "on!: Date",
                  i.id AS item,
                  e.format AS "format: Format",
                  e.page_count
           FROM library_items i
           JOIN readings r ON r.library_item_id = i.id
           JOIN editions e ON e.id = i.edition_id
           WHERE i.user_id = $1 AND r.outcome = 'finished'
           ORDER BY r.finished_on, r.created_at, r.id"#,
        owner.get(),
    )
    .fetch_all(db)
    .await
}

/// The day, in Paris, `owner` captured their first Quote.
async fn first_quote(db: &PgPool, owner: UserId) -> Result<Option<Date>, sqlx::Error> {
    let at = sqlx::query_scalar!(
        "SELECT min(q.created_at)
         FROM library_items i
         JOIN quotes q ON q.library_item_id = i.id
         WHERE i.user_id = $1",
        owner.get(),
    )
    .fetch_one(db)
    .await?;
    Ok(at.map(|at| clock::in_paris(at).date()))
}

/// The Streak and Badges of a Library's owner, over their whole history.
#[derive(Serialize, ToSchema)]
pub(crate) struct LibraryBadges {
    streak: Streak,
    /// The Badges earned, oldest first. New keys will be added: ignore the
    /// ones you don't know.
    badges: Vec<Badge>,
}

async fn badges_of(state: &AppState, subject: Subject) -> Result<Json<LibraryBadges>, ApiError> {
    let today = state.clock.today_in_paris();
    let (db, owner) = (&state.db, subject.owner);
    let mut gains = pages::gains(db, owner).await?;
    gains.retain(|gain| gain.on <= today);
    let mut finishes = finishes(db, owner).await?;
    finishes.retain(|finish| finish.on <= today);
    let mut days = streak::activity_days(db, owner).await?;
    days.retain(|day| *day <= today);
    let mut given = loans_given::days(db, owner).await?;
    given.retain(|day| *day <= today);
    let history = BadgeHistory {
        finishes,
        gains,
        days,
        first_quote: first_quote(db, owner).await?.filter(|day| *day <= today),
        goals: goals::all(db, owner).await?,
        loans_given: given,
    };
    Ok(Json(LibraryBadges {
        streak: streak::streak(&history.days, today),
        badges: earned(&history),
    }))
}

/// Get your Streak and Badges.
///
/// The Streak counts consecutive days, in the Europe/Paris calendar, on which
/// you logged progress, started a Reading or finished one. Badges are worked
/// out from your history up to today, so deleting data can remove one.
#[utoipa::path(
    get,
    operation_id = "get_own_library_badges",
    path = "/me/library/badges",
    tag = "stats",
    responses(
        (status = 200, description = "Your Streak and Badges", body = LibraryBadges),
    )
)]
pub(crate) async fn get_own(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<LibraryBadges>, ApiError> {
    badges_of(&state, Subject::own(user.id)).await
}

/// Get the Streak and Badges of a Library.
///
/// Open to everyone who may view the Library. Another User's private Library,
/// for Admins too, answers 404 exactly like a Library that does not exist.
#[utoipa::path(
    get,
    operation_id = "get_library_badges",
    path = "/libraries/{id}/badges",
    tag = "stats",
    params(("id" = Uuid, Path, description = "Library id")),
    responses(
        (status = 200, description = "The owner's Streak and Badges", body = LibraryBadges),
        (status = 404, description = "No such Library, or it is private and not yours", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn get_of_library(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<LibraryId>,
) -> Result<Json<LibraryBadges>, ApiError> {
    let subject = Subject::of_library(&state.db, user.id, id).await?;
    badges_of(&state, subject).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::goals::GoalUnit;
    use BadgeKey::*;
    use time::macros::date;

    const START: Date = date!(2026 - 01 - 01);

    /// The day `n` days after the first of January 2026.
    fn day(n: i64) -> Date {
        START + time::Duration::days(n)
    }

    fn finish(n: i64, format: Format, page_count: Option<i32>) -> Finish {
        Finish {
            on: day(n),
            item: Uuid::now_v7(),
            format,
            page_count,
        }
    }

    fn paper(n: i64) -> Finish {
        finish(n, Format::Physical, None)
    }

    fn goal(year: i32, unit: GoalUnit, target: i32) -> ReadingGoal {
        ReadingGoal { year, unit, target }
    }

    fn keys(history: &BadgeHistory) -> Vec<(BadgeKey, Date)> {
        earned(history)
            .iter()
            .map(|b| (b.key, b.earned_on.0))
            .collect()
    }

    #[test]
    fn a_threshold_badge_is_named_for_its_number() {
        let named = |prefix: &str, key: BadgeKey, n: String| {
            assert_eq!(serde_json::to_value(key).unwrap(), format!("{prefix}_{n}"));
        };
        for (key, n) in BOOKS {
            named("books_finished", key, n.to_string());
        }
        for (key, n) in STREAKS {
            named("streak", key, n.to_string());
        }
        for (key, n) in PAGES {
            named("pages", key, n.to_string());
        }
    }

    #[test]
    fn no_history_earns_nothing() {
        assert_eq!(keys(&BadgeHistory::default()), []);
    }

    #[test]
    fn the_nth_finish_earns_the_books_badges() {
        let history = BadgeHistory {
            finishes: (0..500).map(paper).collect(),
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [
                (BooksFinished1, day(0)),
                (BooksFinished10, day(9)),
                (BooksFinished25, day(24)),
                (BooksFinished50, day(49)),
                (BooksFinished100, day(99)),
                (BooksFinished250, day(249)),
                (BooksFinished500, day(499)),
            ]
        );
    }

    #[test]
    fn a_streak_badge_is_dated_in_the_first_run_long_enough() {
        // Six days, a break, then a year and more without one.
        let history = BadgeHistory {
            days: (0..6).chain(10..400).map(day).collect(),
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [
                (Streak7, day(16)),
                (Streak30, day(39)),
                (Streak100, day(109)),
                (Streak365, day(374)),
            ]
        );
    }

    #[test]
    fn the_third_format_completes_the_set() {
        let history = BadgeHistory {
            finishes: vec![
                finish(0, Format::Ebook, None),
                finish(1, Format::Ebook, None),
                finish(2, Format::Audio, None),
                finish(3, Format::Physical, None),
            ],
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [(BooksFinished1, day(0)), (AllFormats, day(3))]
        );
    }

    #[test]
    fn a_long_book_has_800_pages_or_more() {
        let history = BadgeHistory {
            finishes: vec![
                finish(0, Format::Physical, Some(799)),
                finish(1, Format::Physical, Some(800)),
                finish(2, Format::Physical, Some(900)),
            ],
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [(BooksFinished1, day(0)), (LongBook, day(1))]
        );
    }

    #[test]
    fn the_second_finish_of_one_item_is_the_first_reread() {
        let again = |n, item| Finish { item, ..paper(n) };
        let (one, two) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let history = BadgeHistory {
            finishes: vec![again(0, one), again(1, two), again(2, two), again(3, one)],
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [(BooksFinished1, day(0)), (FirstReread, day(2))]
        );
    }

    #[test]
    fn pages_badges_are_dated_when_the_running_total_gets_there() {
        let gain = |n, pages| Gain { on: day(n), pages };
        let history = BadgeHistory {
            gains: vec![gain(0, 9_999), gain(1, 1), gain(2, 39_999), gain(3, 1)],
            ..BadgeHistory::default()
        };
        assert_eq!(keys(&history), [(Pages10000, day(1)), (Pages50000, day(3))]);
    }

    #[test]
    fn each_goal_reached_is_a_badge_of_its_year() {
        let history = BadgeHistory {
            finishes: vec![paper(-10), paper(1)],
            gains: vec![Gain {
                on: day(1),
                pages: 300,
            }],
            goals: vec![
                goal(2025, GoalUnit::Books, 1),
                goal(2026, GoalUnit::Pages, 300),
                goal(2027, GoalUnit::Books, 1),
            ],
            ..BadgeHistory::default()
        };
        let goals: Vec<_> = earned(&history)
            .iter()
            .filter(|b| b.key == ReadingGoalReached)
            .map(|b| (b.year, b.earned_on.0))
            .collect();
        assert_eq!(goals, [(Some(2025), day(-10)), (Some(2026), day(1))]);
    }

    #[test]
    fn badges_of_one_day_come_in_list_order() {
        let history = BadgeHistory {
            finishes: vec![finish(1, Format::Physical, Some(800))],
            first_quote: Some(day(1)),
            goals: vec![goal(2026, GoalUnit::Books, 1)],
            days: (-5..2).map(day).collect(),
            ..BadgeHistory::default()
        };
        assert_eq!(
            keys(&history),
            [
                (BooksFinished1, day(1)),
                (Streak7, day(1)),
                (ReadingGoalReached, day(1)),
                (LongBook, day(1)),
                (FirstQuote, day(1)),
            ]
        );
    }
}
