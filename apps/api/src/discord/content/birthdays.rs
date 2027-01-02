//! Birthdays: a text the bot posts on a day of each year, in the Guilds it
//! names. There is no "all Guilds". `discord::timed_posts` posts them.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::{Date, Month};
use twilight_model::id::{Id, marker::GuildMarker};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    ContentWrite,
    scope::{Scope, replace_links},
};
use crate::discord::posts::MESSAGE_CHARS;
use crate::{
    auth::AdminUser,
    error::{ApiError, Problem},
    extract::{Json, Path},
    ids::BirthdayId,
    state::AppState,
    text,
};

const MAX_NAME_CHARS: usize = crate::limits::DISCORD_NAME_CHARS;

/// A Birthday as the bot holds it.
#[derive(PartialEq, Eq)]
pub(crate) struct Cached {
    pub id: Uuid,
    pub month: i16,
    pub day: i16,
    pub body: String,
    /// Discord's ids of the Guilds it is posted in.
    pub guilds: Vec<Id<GuildMarker>>,
}

/// The text is what a friend wrote, and the date is someone's.
impl std::fmt::Debug for Cached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Birthday")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Every Birthday, those of one day by name.
pub(super) async fn cached(db: &PgPool) -> Result<Vec<Cached>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT b.id, b.month, b.day, b.body,
                  ARRAY(SELECT g.discord_id FROM birthday_guilds l
                        JOIN guilds g ON g.id = l.guild_id
                        WHERE l.birthday_id = b.id ORDER BY g.discord_id) AS "discord_ids!"
           FROM birthdays b ORDER BY b.month, b.day, lower(b.name), b.id"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Cached {
            id: row.id,
            month: row.month,
            day: row.day,
            body: row.body,
            guilds: (row.discord_ids.into_iter())
                .filter_map(|id| Id::new_checked(id.cast_unsigned()))
                .collect(),
        })
        .collect())
}

/// A text the bot posts on a day of each year.
#[derive(Serialize, ToSchema)]
pub(crate) struct Birthday {
    id: Uuid,
    /// Who it is for, to tell entries apart. Never posted, and not unique.
    name: String,
    /// 1 to 12.
    month: i16,
    /// The day of the month. 29 February is posted on the 28th in other years.
    day: i16,
    body: String,
    /// The Guilds it is posted in. Empty, it is posted nowhere: its Guilds
    /// were deleted.
    guild_ids: Vec<Uuid>,
}

/// The only column list of a `Birthday`: `$tail` filters and orders
/// `birthdays b`.
macro_rules! birthday_query {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            Birthday,
            r#"SELECT b.id, b.name, b.month, b.day, b.body,
                      ARRAY(SELECT l.guild_id FROM birthday_guilds l WHERE l.birthday_id = b.id
                            ORDER BY l.guild_id) AS "guild_ids!"
               FROM birthdays b "# + $tail
            $(, $arg)*
        )
    };
}

/// A Birthday as an Admin writes it, whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct BirthdayInput {
    /// 1 to 50 characters, on one line. Trimmed.
    name: String,
    /// 1 to 12.
    month: i16,
    /// A day that month has, 29 February included.
    day: i16,
    /// 1 to 2000 characters. Trimmed.
    body: String,
    /// At least one.
    guild_ids: Vec<Uuid>,
}

struct Written {
    name: String,
    month: i16,
    day: i16,
    body: String,
    guild_ids: Vec<Uuid>,
}

/// Whether some year has this date.
fn is_a_date(month: i16, day: i16) -> bool {
    // A leap year has them all.
    let month = u8::try_from(month)
        .ok()
        .and_then(|m| Month::try_from(m).ok());
    let day = u8::try_from(day).ok();
    month
        .zip(day)
        .is_some_and(|(month, day)| Date::from_calendar_date(2000, month, day).is_ok())
}

impl BirthdayInput {
    fn checked(self) -> Result<Written, ApiError> {
        let name = text::typed(&self.name, MAX_NAME_CHARS)
            .filter(|name| !name.chars().any(char::is_control))
            .ok_or_else(|| {
                ApiError::Validation(format!(
                    "name must be 1 to {MAX_NAME_CHARS} characters on one line"
                ))
            })?;
        let body = text::typed(&self.body, MESSAGE_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("body must be 1 to {MESSAGE_CHARS} characters"))
        })?;
        if !is_a_date(self.month, self.day) {
            return Err(ApiError::Validation("month and day are not a date".into()));
        }
        if self.guild_ids.is_empty() {
            return Err(ApiError::Validation("guild_ids must name a Guild".into()));
        }
        Ok(Written {
            name,
            month: self.month,
            day: self.day,
            body,
            guild_ids: Scope::typed(false, self.guild_ids)?.guild_ids,
        })
    }
}

/// List every Birthday.
///
/// Admin only. Through the year, those of one day by name.
#[utoipa::path(
    get,
    operation_id = "list_birthdays",
    path = "/discord/birthdays",
    tag = "discord",
    responses((status = 200, description = "All Birthdays", body = Vec<Birthday>))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Birthday>>, ApiError> {
    let birthdays = birthday_query!("ORDER BY b.month, b.day, lower(b.name), b.id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(birthdays))
}

/// Create a Birthday.
///
/// Admin only. One dated today, written after 08:00 in Paris, is posted at once.
#[utoipa::path(
    post,
    operation_id = "create_birthday",
    path = "/discord/birthdays",
    tag = "discord",
    request_body = BirthdayInput,
    responses(
        (status = 201, description = "The new Birthday", body = Birthday),
        (status = 422, description = "A text too short or too long, not a date, or no known Guild", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<BirthdayInput>,
) -> Result<(StatusCode, Json<Birthday>), ApiError> {
    let new = input.checked()?;
    let id = BirthdayId::new().get();
    let mut tx = ContentWrite::begin(&state).await?;
    sqlx::query!(
        "INSERT INTO birthdays (id, name, month, day, body, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
        id,
        new.name,
        new.month,
        new.day,
        new.body,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    replace_links!(tx, "birthday_guilds", "birthday_id", id, &new.guild_ids).await?;
    let birthday = birthday_query!("WHERE b.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(birthday)))
}

/// Replace a Birthday.
///
/// Admin only. Every field is taken from the body. A Guild it was already
/// posted in today does not get it again.
#[utoipa::path(
    put,
    operation_id = "replace_birthday",
    path = "/discord/birthdays/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Birthday id")),
    request_body = BirthdayInput,
    responses(
        (status = 200, description = "The Birthday as it is now", body = Birthday),
        (status = 404, description = "No Birthday with this id", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A text too short or too long, not a date, or no known Guild", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn replace(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BirthdayId>,
    Json(input): Json<BirthdayInput>,
) -> Result<Json<Birthday>, ApiError> {
    let new = input.checked()?;
    let id = id.get();
    let mut tx = ContentWrite::begin(&state).await?;
    // First: it holds the row, so two replacements cannot mix their Guilds.
    let done = sqlx::query!(
        "UPDATE birthdays SET name = $2, month = $3, day = $4, body = $5, updated_at = $6
         WHERE id = $1",
        id,
        new.name,
        new.month,
        new.day,
        new.body,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    replace_links!(tx, "birthday_guilds", "birthday_id", id, &new.guild_ids).await?;
    let birthday = birthday_query!("WHERE b.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(birthday))
}

/// Delete a Birthday for good.
///
/// Admin only.
#[utoipa::path(
    delete,
    operation_id = "delete_birthday",
    path = "/discord/birthdays/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Birthday id")),
    responses(
        (status = 204, description = "The Birthday is deleted"),
        (status = 404, description = "No Birthday with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<BirthdayId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = ContentWrite::begin(&state).await?;
    let done = sqlx::query!("DELETE FROM birthdays WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
