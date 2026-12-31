//! The Guild scope every content kind has: all Guilds, or only the listed ones.
//!
//! Each kind has its own link table, `<kind>_guilds (<kind>_id, guild_id)`, and
//! writes it with [`replace_links`]. An entry that is not in all Guilds and has
//! no link shows nowhere: nothing ever widens it.

use std::collections::HashSet;

use uuid::Uuid;

use crate::error::ApiError;

/// Where an entry shows, as an Admin chose it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scope {
    pub all_guilds: bool,
    /// Empty when in all Guilds.
    pub guild_ids: Vec<Uuid>,
}

impl Scope {
    /// What a request asks for: at least one Guild unless all of them.
    pub(crate) fn typed(all_guilds: bool, mut guild_ids: Vec<Uuid>) -> Result<Self, ApiError> {
        if all_guilds {
            guild_ids.clear();
        } else if guild_ids.is_empty() {
            return Err(ApiError::Validation(
                "guild_ids must name a Guild when all_guilds is false".into(),
            ));
        }
        guild_ids.sort_unstable();
        guild_ids.dedup();
        Ok(Self {
            all_guilds,
            guild_ids,
        })
    }
}

/// Refusal of a link to a Guild that does not exist, or no longer does.
pub(crate) fn unknown_guild() -> ApiError {
    ApiError::Validation("guild_ids names no such Guild".into())
}

/// Replace an entry's links with `guild_ids`, within a [`ContentWrite`], so
/// that the bot reads them once committed. `$table` and `$entry` are the link
/// table and its column for the entry, whose row the write holds already.
///
/// [`ContentWrite`]: super::write::ContentWrite
///
/// The Guilds it is or will be linked to are held first, in id order: a Guild's
/// deletion takes the Guild, then its links, so taking them the other way round
/// would deadlock with it.
macro_rules! replace_links {
    ($write:expr, $table:literal, $entry:literal, $id:expr, $guild_ids:expr) => {{
        async {
            let write: &mut crate::discord::content::ContentWrite<'_> = &mut $write;
            let conn: &mut sqlx::PgConnection = write;
            sqlx::query!(
                "SELECT id FROM guilds
                 WHERE id = ANY($1) OR id IN (SELECT guild_id FROM "
                    + $table
                    + " WHERE "
                    + $entry
                    + " = $2)
                 ORDER BY id
                 FOR KEY SHARE",
                $guild_ids as &[uuid::Uuid],
                $id
            )
            .fetch_all(&mut *conn)
            .await?;
            sqlx::query!("DELETE FROM " + $table + " WHERE " + $entry + " = $1", $id)
                .execute(&mut *conn)
                .await?;
            sqlx::query!(
                "INSERT INTO "
                    + $table
                    + " ("
                    + $entry
                    + ", guild_id)
                 SELECT $1, unnest($2::uuid[])",
                $id,
                $guild_ids as &[uuid::Uuid],
            )
            .execute(&mut *conn)
            .await
            .map_err(crate::error::on_constraint(
                concat!($table, "_guild_id_fkey"),
                crate::discord::content::scope::unknown_guild(),
            ))?;
            Ok::<(), crate::error::ApiError>(())
        }
    }};
}
pub(crate) use replace_links;

/// Where a cached entry shows, by Discord's ids of the Guilds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shown {
    all_guilds: bool,
    guilds: HashSet<i64>,
}

impl Shown {
    pub(super) fn new(all_guilds: bool, discord_ids: Vec<i64>) -> Self {
        Self {
            all_guilds,
            guilds: discord_ids.into_iter().collect(),
        }
    }

    pub(crate) fn in_guild(&self, guild: u64) -> bool {
        self.all_guilds || self.guilds.contains(&guild.cast_signed())
    }
}
