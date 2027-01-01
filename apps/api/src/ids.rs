//! Typed ids, so a User's id cannot be passed where a Library Item's is
//! expected. On the wire and in SQL every id is a plain UUID v7: response
//! types keep `Uuid` fields, and queries bind `id.get()`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! id {
    ($($(#[$doc:meta])* $vis:vis $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        $vis struct $name(Uuid);

        impl $name {
            /// A fresh UUID v7 id.
            $vis fn new() -> Self {
                Self(Uuid::now_v7())
            }

            $vis fn get(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl From<Uuid> for $name {
            fn from(id: Uuid) -> Self {
                Self(id)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    )+};
}

id! {
    /// A User.
    pub UserId,
    /// An Author.
    pub(crate) AuthorId,
    /// A Book club.
    pub(crate) BookClubId,
    /// An image of a Blog Post.
    pub(crate) BlogImageId,
    /// A Blog Post.
    pub(crate) BlogPostId,
    /// A Library.
    pub(crate) LibraryId,
    /// A Library Item.
    pub(crate) LibraryItemId,
    /// A Loan of a Library Item.
    pub(crate) LoanId,
    /// A Meeting of the book club.
    pub(crate) MeetingId,
    /// A Quote.
    pub(crate) QuoteId,
    /// An Edition, shared or manual.
    pub(crate) EditionId,
    /// A Series.
    pub(crate) SeriesId,
    /// A Reading.
    pub(crate) ReadingId,
    /// A Progress entry of a Reading.
    pub(crate) ProgressEntryId,
    /// A Sitting of a Reading.
    pub(crate) SittingId,
    /// A Tag.
    pub(crate) TagId,
    /// A Guild.
    pub(crate) GuildId,
    /// A Song the bot can sing.
    pub(crate) SongId,
    /// A Trigger of the bot.
    pub(crate) TriggerId,
    /// A reply of a bot command.
    pub(crate) CommandReplyId,
    /// A Birthday the bot posts.
    pub(crate) BirthdayId,
    /// A reply the bot posts now and then.
    pub(crate) RandomReplyId,
}
