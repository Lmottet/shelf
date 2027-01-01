//! A cover for an Edition imported from Audible, whose export names none: one
//! another Edition of the book has, else one Open Library has.
//!
//! Only a confident match is taken: the same title (case, accents and bracketed
//! suffixes and a closing "Book 2" aside), and one Author's surname in common.
//! Failing that, a title with a subtitle only the other side has. Anything else
//! stays blank.

use uuid::Uuid;

use super::{Answer, IsbnLookup};
use crate::{
    editions::{CoverUrl, Edition, stored},
    error::ApiError,
    ids::{EditionId, UserId},
    typeahead,
};

/// A book that has a cover.
pub(super) struct Covered {
    pub(super) title: String,
    pub(super) authors: Vec<String>,
    pub(super) cover: CoverUrl,
}

impl IsbnLookup {
    /// Give the Edition a cover, if it is an imported one without any and no
    /// Admin has corrected it; the Edition either way.
    pub(crate) async fn find_cover(
        &self,
        user: UserId,
        id: EditionId,
    ) -> Result<Edition, ApiError> {
        let wanted = sqlx::query!(
            r#"SELECT e.title,
                      (e.asin IS NOT NULL AND e.cover_url IS NULL AND NOT e.admin_locked) AS "is_wanted!",
                      ARRAY(SELECT a.name FROM edition_authors ea JOIN authors a ON a.id = ea.author_id
                            WHERE ea.edition_id = e.id ORDER BY ea.position) AS "authors!"
               FROM editions e WHERE e.id = $1"#,
            id.get(),
        )
        .fetch_optional(&self.db)
        .await?
        .ok_or(ApiError::NotFound)?;
        // Searched for before the transaction: no connection is held while a provider answers.
        let cover = if wanted.is_wanted {
            self.per_user_covers.check(&user.to_string())?;
            self.cover_of(id.get(), &wanted.title, &wanted.authors)
                .await?
        } else {
            None
        };
        let mut tx = self.db.begin().await?;
        if let Some(cover) = cover {
            sqlx::query!(
                "UPDATE editions SET cover_url = $2, updated_at = $3
                 WHERE id = $1 AND cover_url IS NULL AND NOT admin_locked",
                id.get(),
                cover as CoverUrl,
                self.clock.now(),
            )
            .execute(&mut *tx)
            .await?;
        }
        let edition = stored(&mut tx, id).await?;
        tx.commit().await?;
        Ok(edition)
    }

    async fn cover_of(
        &self,
        id: Uuid,
        title: &str,
        authors: &[String],
    ) -> Result<Option<CoverUrl>, ApiError> {
        // An export without Authors leaves nothing to be sure by.
        let Some(author) = authors.first() else {
            return Ok(None);
        };
        let sought = bare(title);
        let held = sqlx::query!(
            r#"SELECT e.title, e.cover_url AS "cover!: CoverUrl",
                      ARRAY(SELECT a.name FROM edition_authors ea JOIN authors a ON a.id = ea.author_id
                            WHERE ea.edition_id = e.id) AS "authors!"
               FROM editions e
               WHERE e.id <> $1 AND e.cover_url IS NOT NULL
                 AND strpos(match_key(e.title), match_key($2)) > 0
               ORDER BY e.created_at, e.id"#,
            id,
            sought,
        )
        .fetch_all(&self.db)
        .await?
        .into_iter()
        .map(|row| Covered {
            title: row.title,
            authors: row.authors,
            cover: row.cover,
        })
        .collect();
        // The very title, held or found, before one that only adds a subtitle.
        let held = self.matching(title, authors, held).await?;
        if let Some((Match::Title, cover)) = held {
            return Ok(Some(cover));
        }
        let found = match self.open_library.search(sought, author).await {
            Answer::Known(found) => self.matching(title, authors, found).await?,
            Answer::Unknown => None,
            Answer::Unavailable => {
                return Err(ApiError::Upstream("Open Library is unavailable".into()));
            }
        };
        let best = [held, found]
            .into_iter()
            .flatten()
            .min_by_key(|(how, _)| *how);
        Ok(best.map(|(_, cover)| cover))
    }

    /// The closest cover of a book that is this one.
    async fn matching(
        &self,
        title: &str,
        authors: &[String],
        found: Vec<Covered>,
    ) -> Result<Option<(Match, CoverUrl)>, ApiError> {
        if found.is_empty() {
            return Ok(None);
        }
        // Everything is compared as the database matches names.
        let mut names = vec![title.to_owned()];
        names.extend(authors.iter().cloned());
        for one in &found {
            names.push(one.title.clone());
            names.extend(one.authors.iter().cloned());
        }
        let mut keys = typeahead::keys(&self.db, &names).await?.into_iter();
        let ours = keys.next().unwrap_or_default();
        let surnames: Vec<String> = keys
            .by_ref()
            .take(authors.len())
            .map(|name| surname(&name))
            .collect();
        let matches = found.into_iter().filter_map(|one| {
            let theirs = keys.next().unwrap_or_default();
            let by: Vec<String> = keys
                .by_ref()
                .take(one.authors.len())
                .map(|name| surname(&name))
                .collect();
            let shares = by.iter().any(|name| surnames.contains(name));
            let how = same_title(&ours, &theirs).filter(|_| shares)?;
            Some((how, one.cover))
        });
        // The first of the closest.
        Ok(matches.min_by_key(|(how, _)| *how))
    }
}

/// How two titles are one book's, the closer first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Title,
    /// Theirs adds a subtitle.
    Subtitled,
}

/// A title without what stands in brackets after it, or a closing ", Book 2".
/// "Vol. 2" stays: it is what tells one volume from the next.
fn bare(title: &str) -> &str {
    let end = title.find(['(', '[']).unwrap_or(title.len());
    let title = title[..end].trim();
    let is_number = |tail: &str| {
        let tail = tail.to_ascii_lowercase();
        let digits = tail.strip_prefix("book ");
        digits.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    match title.rsplit_once(", ") {
        Some((head, tail)) if is_number(tail) => head,
        _ => title,
    }
}

/// Whether the second title, both as match keys, is the first book. A comic is
/// not the book it is drawn from.
fn same_title(ours: &str, theirs: &str) -> Option<Match> {
    let is_drawn = |title: &str| {
        ["comic", "manga", "graphic novel"]
            .iter()
            .any(|w| title.contains(w))
    };
    if is_drawn(theirs) && !is_drawn(ours) {
        return None;
    }
    let ours = bare(ours);
    let theirs = bare(theirs);
    let head = theirs.split_once(':').map(|(head, _)| head.trim());
    if ours.is_empty() {
        None
    } else if ours == theirs {
        Some(Match::Title)
    } else {
        (head == Some(ours)).then_some(Match::Subtitled)
    }
}

/// The last word of a name's match key; initials and full stops aside.
fn surname(name: &str) -> String {
    let last = name.split([' ', '.']).rfind(|word| !word.is_empty());
    last.unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_the_same_but_for_brackets_a_book_number_and_a_subtitle_of_theirs() {
        let exact = Some(Match::Title);
        assert_eq!(same_title("eldest (inheritance, book 2)", "eldest"), exact);
        assert_eq!(same_title("harry potter, book 2", "harry potter"), exact);
        assert_eq!(
            same_title("dune", "dune: house atreides"),
            Some(Match::Subtitled)
        );
        for (ours, theirs) in [
            ("his dark materials: the subtle knife", "his dark materials"),
            ("solo leveling, vol. 1", "solo leveling, vol. 1 (comic)"),
            ("solo leveling, vol. 1", "solo leveling, vol. 2"),
            ("dune", "dune messiah"),
        ] {
            assert_eq!(same_title(ours, theirs), None, "{ours} / {theirs}");
        }
    }
}
