//! A Meeting's References: the shared Editions and Series it discusses, in
//! order, shown as cards from the live catalogue. The only writer of
//! `meeting_references`. Nothing here reads any Library.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    editions::{self, Edition},
    error::{ApiError, ProblemCode},
};

const MAX_REFERENCES: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MeetingReferenceKind {
    Edition,
    Series,
}

/// A book or a Series a Meeting is to discuss.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct MeetingReferenceInput {
    kind: MeetingReferenceKind,
    id: Uuid,
}

/// A Series as a card names it.
#[derive(Serialize, ToSchema)]
pub(crate) struct MeetingSeries {
    id: Uuid,
    name: String,
}

/// A Reference as its card: the catalogue's current metadata.
#[derive(Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum MeetingReference {
    Edition { edition: Box<Edition> },
    Series { series: MeetingSeries },
}

/// What an Admin sent, as it is to be kept: a repeated target keeps its first
/// place.
pub(super) struct References(Vec<MeetingReferenceInput>);

impl References {
    pub(super) fn checked(input: Vec<MeetingReferenceInput>) -> Result<Self, ApiError> {
        let mut seen = HashSet::new();
        let targets: Vec<_> = input.into_iter().filter(|r| seen.insert(*r)).collect();
        if targets.len() > MAX_REFERENCES {
            return Err(ApiError::Validation(format!(
                "references: a Meeting takes at most {MAX_REFERENCES}"
            )));
        }
        Ok(Self(targets))
    }

    fn ids(&self, kind: MeetingReferenceKind) -> Vec<Uuid> {
        let of_kind = self.0.iter().filter(|r| r.kind == kind);
        of_kind.map(|r| r.id).collect()
    }

    /// Refuse a target that is not in the shared catalogue, and hold the others
    /// until commit, so that none is deleted or merged away under the write. A
    /// manual Edition is refused like an unknown id: it stays private.
    ///
    /// Ask before locking the Meeting: targets are locked first, in id order, as
    /// a merge locks its pair.
    pub(super) async fn hold_targets(&self, tx: &mut PgConnection) -> Result<(), ApiError> {
        let editions = sqlx::query_scalar!(
            "SELECT id FROM editions WHERE id = ANY($1) AND created_by IS NULL
             ORDER BY id FOR KEY SHARE",
            &self.ids(MeetingReferenceKind::Edition),
        )
        .fetch_all(&mut *tx)
        .await?;
        let series = sqlx::query_scalar!(
            "SELECT id FROM series WHERE id = ANY($1) ORDER BY id FOR KEY SHARE",
            &self.ids(MeetingReferenceKind::Series),
        )
        .fetch_all(&mut *tx)
        .await?;
        if editions.len() + series.len() < self.0.len() {
            return Err(ApiError::Refused {
                code: ProblemCode::ReferenceNotFound,
                detail: "a Reference names nothing in the shared catalogue".into(),
            });
        }
        Ok(())
    }

    /// Make these the References of `meeting`, in place of any it had. The
    /// caller holds the targets and the Meeting.
    pub(super) async fn replace(
        &self,
        tx: &mut PgConnection,
        meeting: Uuid,
    ) -> Result<(), ApiError> {
        let of = |kind| {
            let ids = self.0.iter().map(|r| (r.kind == kind).then_some(r.id));
            ids.collect::<Vec<Option<Uuid>>>()
        };
        sqlx::query!(
            "DELETE FROM meeting_references WHERE meeting_id = $1",
            meeting
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query!(
            "INSERT INTO meeting_references (meeting_id, position, edition_id, series_id)
             SELECT $1, position::int, edition_id, series_id
             FROM unnest($2::uuid[], $3::uuid[])
                  WITH ORDINALITY AS t (edition_id, series_id, position)",
            meeting,
            &of(MeetingReferenceKind::Edition) as &[Option<Uuid>],
            &of(MeetingReferenceKind::Series) as &[Option<Uuid>],
        )
        .execute(&mut *tx)
        .await?;
        Ok(())
    }
}

/// Hold the Meetings referencing `series` until commit. Whatever writes
/// Reference rows without writing a Meeting asks for them first, after its own
/// targets and any Posts, and before any row: a merge, which moves them, and a
/// deletion, whose cascade takes them. Cancelled and past Meetings count too.
///
/// The caller holds `series` `FOR UPDATE`, so that no Meeting starts referencing
/// it meanwhile.
pub(crate) async fn lock_meetings(
    tx: &mut PgConnection,
    series: Uuid,
) -> Result<Vec<Uuid>, ApiError> {
    let meetings = sqlx::query_scalar!(
        "SELECT id FROM meetings
         WHERE id IN (SELECT meeting_id FROM meeting_references WHERE series_id = $1)
         ORDER BY id FOR UPDATE",
        series,
    )
    .fetch_all(tx)
    .await?;
    Ok(meetings)
}

/// Point the References to `from`, a Series being merged, at `into`. A Meeting
/// referencing both keeps one, in the earlier place. Changing what the
/// catalogue calls a thing is not a change of the Meeting: nothing is told.
///
/// The caller holds both Series `FOR UPDATE`, and deletes `from` afterwards in
/// the same transaction.
pub(crate) async fn repoint(tx: &mut PgConnection, from: Uuid, into: Uuid) -> Result<(), ApiError> {
    // So that no write, merge or deletion moves their rows in between.
    let meetings = lock_meetings(tx, from).await?;
    // Where both are referenced, the later one goes first, so that the move
    // below never references `into` twice.
    sqlx::query!(
        "DELETE FROM meeting_references r USING meeting_references other
         WHERE r.meeting_id = ANY($3) AND other.meeting_id = r.meeting_id
           AND r.series_id IN ($1, $2) AND other.series_id IN ($1, $2)
           AND r.position > other.position",
        from,
        into,
        &meetings,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE meeting_references SET series_id = $2 WHERE series_id = $1",
        from,
        into,
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE meeting_references r SET position = n.place
         FROM (SELECT meeting_id, position,
                      row_number() OVER (PARTITION BY meeting_id ORDER BY position)::int AS place
               FROM meeting_references WHERE meeting_id = ANY($1)) n
         WHERE r.meeting_id = n.meeting_id AND r.position = n.position AND r.position <> n.place",
        &meetings,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The ordered cards of each of these Meetings; one with none has no entry.
pub(super) async fn of_meetings(
    db: &mut sqlx::PgConnection,
    meetings: &[Uuid],
) -> Result<HashMap<Uuid, Vec<MeetingReference>>, ApiError> {
    let rows = sqlx::query!(
        r#"SELECT r.meeting_id, r.edition_id, s.id AS "series_id?", s.name AS "series_name?"
           FROM meeting_references r
           LEFT JOIN series s ON s.id = r.series_id
           WHERE r.meeting_id = ANY($1)
           ORDER BY r.meeting_id, r.position"#,
        meetings,
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().filter_map(|r| r.edition_id).collect();
    let editions = editions::by_ids(db, &ids).await?;
    let mut cards: HashMap<Uuid, Vec<MeetingReference>> = HashMap::new();
    for row in rows {
        let card = if let Some(id) = row.edition_id {
            editions.get(&id).map(|edition| MeetingReference::Edition {
                edition: Box::new(edition.clone()),
            })
        } else {
            row.series_id
                .zip(row.series_name)
                .map(|(id, name)| MeetingReference::Series {
                    series: MeetingSeries { id, name },
                })
        };
        if let Some(card) = card {
            cards.entry(row.meeting_id).or_default().push(card);
        }
    }
    Ok(cards)
}

/// The title or name of the first Reference of `meeting`, for its pushes.
pub(super) async fn first_subject(db: &PgPool, meeting: Uuid) -> Result<Option<String>, ApiError> {
    let name = sqlx::query_scalar!(
        r#"SELECT COALESCE(e.title, s.name) AS "name!"
           FROM meeting_references r
           LEFT JOIN editions e ON e.id = r.edition_id
           LEFT JOIN series s ON s.id = r.series_id
           WHERE r.meeting_id = $1
           ORDER BY r.position
           LIMIT 1"#,
        meeting,
    )
    .fetch_optional(db)
    .await?;
    Ok(name)
}
