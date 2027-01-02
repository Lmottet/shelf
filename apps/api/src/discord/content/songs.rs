//! Songs: named texts the bot posts on request or at a random time.

use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    ContentWrite,
    scope::{Scope, Shown, replace_links},
};
use crate::discord::posts::MESSAGE_CHARS;
use crate::{
    auth::AdminUser,
    error::{self, ApiError, Problem},
    extract::{Json, Path},
    ids::SongId,
    state::AppState,
    text,
};

const MAX_NAME_CHARS: usize = crate::limits::DISCORD_NAME_CHARS;

/// A Song as the bot holds it.
pub(crate) struct Cached {
    pub id: Uuid,
    pub name: String,
    pub body: String,
    pub shown: Shown,
}

/// The text is what a friend wrote.
impl std::fmt::Debug for Cached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Song")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Every Song, by name.
pub(super) async fn cached(db: &PgPool) -> Result<Vec<Cached>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT s.id, s.name, s.body, s.all_guilds,
                  ARRAY(SELECT g.discord_id FROM song_guilds l
                        JOIN guilds g ON g.id = l.guild_id
                        WHERE l.song_id = s.id) AS "discord_ids!"
           FROM songs s ORDER BY lower(s.name), s.id"#
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Cached {
            id: row.id,
            name: row.name,
            body: row.body,
            shown: Shown::new(row.all_guilds, row.discord_ids),
        })
        .collect())
}

/// A named text the bot posts on request or at a random time.
#[derive(Serialize, ToSchema)]
pub(crate) struct Song {
    id: Uuid,
    /// Unique ignoring case.
    name: String,
    body: String,
    /// Whether it shows in every Guild.
    all_guilds: bool,
    /// The Guilds it shows in when not all of them. Empty with `all_guilds`
    /// false, it shows nowhere: its Guilds were deleted.
    guild_ids: Vec<Uuid>,
}

/// The only column list of a `Song`: `$tail` filters and orders `songs s`.
macro_rules! song_query {
    ($tail:literal $(, $arg:expr)*) => {
        sqlx::query_as!(
            Song,
            r#"SELECT s.id, s.name, s.body, s.all_guilds,
                      ARRAY(SELECT l.guild_id FROM song_guilds l WHERE l.song_id = s.id
                            ORDER BY l.guild_id) AS "guild_ids!"
               FROM songs s "# + $tail
            $(, $arg)*
        )
    };
}

/// A Song as an Admin writes it, whole.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SongInput {
    /// 1 to 50 characters, unique ignoring case. Trimmed.
    name: String,
    /// 1 to 2000 characters. Trimmed.
    body: String,
    all_guilds: bool,
    /// At least one when `all_guilds` is false; ignored when it is true.
    guild_ids: Vec<Uuid>,
}

struct Written {
    name: String,
    body: String,
    scope: Scope,
}

impl SongInput {
    fn checked(self) -> Result<Written, ApiError> {
        let name = text::typed(&self.name, MAX_NAME_CHARS)
            // It is one line of `/songs`.
            .filter(|name| !name.chars().any(char::is_control))
            .ok_or_else(|| {
                ApiError::Validation(format!(
                    "name must be 1 to {MAX_NAME_CHARS} characters on one line"
                ))
            })?;
        let body = text::typed(&self.body, MESSAGE_CHARS).ok_or_else(|| {
            ApiError::Validation(format!("body must be 1 to {MESSAGE_CHARS} characters"))
        })?;
        Ok(Written {
            name,
            body,
            scope: Scope::typed(self.all_guilds, self.guild_ids)?,
        })
    }
}

fn name_taken() -> impl Fn(sqlx::Error) -> ApiError {
    error::taken("songs_name_key", "a Song with this name already exists")
}

/// List every Song.
///
/// Admin only. By name.
#[utoipa::path(
    get,
    operation_id = "list_songs",
    path = "/discord/songs",
    tag = "discord",
    responses((status = 200, description = "All Songs", body = Vec<Song>))
)]
pub(crate) async fn list(
    _admin: AdminUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<Song>>, ApiError> {
    let songs = song_query!("ORDER BY lower(s.name), s.id")
        .fetch_all(&state.db)
        .await?;
    Ok(Json(songs))
}

/// Create a Song.
///
/// Admin only. The bot has it at once.
#[utoipa::path(
    post,
    operation_id = "create_song",
    path = "/discord/songs",
    tag = "discord",
    request_body = SongInput,
    responses(
        (status = 201, description = "The new Song", body = Song),
        (status = 409, description = "A Song with this name exists", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A text too short or too long, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn create(
    _admin: AdminUser,
    State(state): State<AppState>,
    Json(input): Json<SongInput>,
) -> Result<(StatusCode, Json<Song>), ApiError> {
    let new = input.checked()?;
    let id = SongId::new().get();
    let mut tx = ContentWrite::begin(&state).await?;
    sqlx::query!(
        "INSERT INTO songs (id, name, body, all_guilds, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $5)",
        id,
        new.name,
        new.body,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(name_taken())?;
    replace_links!(tx, "song_guilds", "song_id", id, &new.scope.guild_ids).await?;
    let song = song_query!("WHERE s.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(song)))
}

/// Replace a Song.
///
/// Admin only. Every field is taken from the body. The bot has it at once.
#[utoipa::path(
    put,
    operation_id = "replace_song",
    path = "/discord/songs/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Song id")),
    request_body = SongInput,
    responses(
        (status = 200, description = "The Song as it is now", body = Song),
        (status = 404, description = "No Song with this id", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another Song has this name", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "A text too short or too long, or a wrong Guild scope", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn replace(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<SongId>,
    Json(input): Json<SongInput>,
) -> Result<Json<Song>, ApiError> {
    let new = input.checked()?;
    let id = id.get();
    let mut tx = ContentWrite::begin(&state).await?;
    // First: it holds the row, so two replacements cannot mix their Guilds.
    let done = sqlx::query!(
        "UPDATE songs SET name = $2, body = $3, all_guilds = $4, updated_at = $5
         WHERE id = $1",
        id,
        new.name,
        new.body,
        new.scope.all_guilds,
        state.clock.now(),
    )
    .execute(&mut *tx)
    .await
    .map_err(name_taken())?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    replace_links!(tx, "song_guilds", "song_id", id, &new.scope.guild_ids).await?;
    let song = song_query!("WHERE s.id = $1", id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(song))
}

/// Delete a Song for good.
///
/// Admin only.
#[utoipa::path(
    delete,
    operation_id = "delete_song",
    path = "/discord/songs/{id}",
    tag = "discord",
    params(("id" = Uuid, Path, description = "Song id")),
    responses(
        (status = 204, description = "The Song is deleted"),
        (status = 404, description = "No Song with this id", body = Problem, content_type = "application/problem+json"),
    )
)]
pub(crate) async fn delete(
    _admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<SongId>,
) -> Result<StatusCode, ApiError> {
    let mut tx = ContentWrite::begin(&state).await?;
    let done = sqlx::query!("DELETE FROM songs WHERE id = $1", id.get())
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
