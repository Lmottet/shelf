//! The limits the apps copy (`LIMITS` in `@shelf/shared`): `rule-examples.json` holds both sides to
//! them. A limit no app copies stays with its module.

pub(crate) const BOOK_CLUB_NAME_CHARS: usize = 60;
pub(crate) const TITLE_CHARS: usize = 500;
pub(crate) const NAME_CHARS: usize = 500;
pub(crate) const COVER_URL_BYTES: usize = 2_048;
pub(crate) const SERIES_POSITION_CHARS: usize = 50;
pub(crate) const EDITION_AUTHORS: usize = 50;
pub(crate) const PAGES: i32 = 100_000;
pub(crate) const CHAPTERS: i32 = 10_000;
pub(crate) const MINUTES: i32 = 100_000;
pub(crate) const NOTES_CHARS: usize = 20_000;
pub(crate) const QUOTE_CHARS: usize = 1_000;
pub(crate) const QUOTE_LOCATION: i32 = 100_000;
pub(crate) const BORROWER_NAME_CHARS: usize = 100;
pub(crate) const TAG_NAME_CHARS: usize = 50;
pub(crate) const TAG_NOTE_CHARS: usize = 1_000;
pub(crate) const POST_TITLE_CHARS: usize = 200;
pub(crate) const POST_EXCERPT_CHARS: usize = 300;
pub(crate) const POST_BODY_CHARS: usize = 100_000;
pub(crate) const POST_SLUG_CHARS: usize = 80;
pub(crate) const POST_REFERENCES: usize = 30;
pub(crate) const IMAGE_ALT_CHARS: usize = 300;
pub(crate) const IMAGE_BYTES: u64 = 5 * 1024 * 1024;
pub(crate) const MEETING_PLACE_CHARS: usize = 200;
pub(crate) const MEETING_LINK_CHARS: usize = 2_000;
pub(crate) const MEETING_DESCRIPTION_CHARS: usize = 2_000;
pub(crate) const MEETING_REFERENCES: usize = 10;
pub(crate) const KEYWORDS: usize = 20;
pub(crate) const KEYWORD_MIN_CHARS: usize = 2;
pub(crate) const KEYWORD_MAX_CHARS: usize = 100;
/// What one Discord message holds.
pub(crate) const MESSAGE_CHARS: usize = 2_000;
/// The name of a Song or of a Birthday.
pub(crate) const DISCORD_NAME_CHARS: usize = 50;
pub(crate) const GOAL_BOOKS: i32 = 10_000;
pub(crate) const GOAL_PAGES: i32 = 10_000_000;

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn are_those_the_apps_copy() {
        let examples: Value = serde_json::from_str(include_str!(
            "../../../packages/shared/src/rule-examples.json"
        ))
        .expect("rule-examples.json parses");
        let limits = json!({
            "bookClubName": BOOK_CLUB_NAME_CHARS,
            "title": TITLE_CHARS,
            "name": NAME_CHARS,
            "coverUrlBytes": COVER_URL_BYTES,
            "seriesPosition": SERIES_POSITION_CHARS,
            "editionAuthors": EDITION_AUTHORS,
            "pages": PAGES,
            "chapters": CHAPTERS,
            "minutes": MINUTES,
            "notes": NOTES_CHARS,
            "quote": QUOTE_CHARS,
            "borrowerName": BORROWER_NAME_CHARS,
            "tagName": TAG_NAME_CHARS,
            "tagNote": TAG_NOTE_CHARS,
            "postTitle": POST_TITLE_CHARS,
            "postExcerpt": POST_EXCERPT_CHARS,
            "postBody": POST_BODY_CHARS,
            "postSlug": POST_SLUG_CHARS,
            "postReferences": POST_REFERENCES,
            "imageAlt": IMAGE_ALT_CHARS,
            "imageBytes": IMAGE_BYTES,
            "meetingPlace": MEETING_PLACE_CHARS,
            "meetingLink": MEETING_LINK_CHARS,
            "meetingDescription": MEETING_DESCRIPTION_CHARS,
            "meetingReferences": MEETING_REFERENCES,
            "keywords": KEYWORDS,
            "keywordMin": KEYWORD_MIN_CHARS,
            "keywordMax": KEYWORD_MAX_CHARS,
            "quoteLocation": QUOTE_LOCATION,
            "message": MESSAGE_CHARS,
            "discordName": DISCORD_NAME_CHARS,
            "goalBooks": GOAL_BOOKS,
            "goalPages": GOAL_PAGES,
        });
        assert_eq!(examples["limits"], limits);
    }
}
