# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

A book club or reading group of about 10–50 people, each invited by an Admin. Members catalogue the books they own and want. They also look at each other's shelves to see what the rest of the group has and is reading. At most two Admins run the site: they send Invitations, curate Tags and write the public blog. Blog readers are the only audience outside the group; they don't sign in.

## Product Purpose

Shelf gives each member one Library of their real books. A Library holds owned books and a Wishlist, Readings (including re-reads and abandoned attempts), ratings, private notes and Tags. Members add a book by scanning or typing its ISBN, so they rarely type metadata by hand. A member can make their Library visible to the group, so everyone can see what the others hold and are reading. Success is a group whose shelves are complete and kept up to date with little effort, and who can browse each other's Libraries.

## Positioning

Shelf is a closed, invite-only space for one reading group, not a public social network. There are no ads, no public profiles, no feed and no recommendation algorithm. It records the specific Editions people own: a collector's and a standard Edition of the same work are different Editions, and Format (physical, ebook, audio) is tracked. Libraries are private unless their owner shares them, and notes are never shown to anyone else.

## Operating Context

- Mobile: a native app for iOS and Android. Members use it with books in hand, at home or in a shop, to scan ISBNs (sometimes a queue of them), add books, log Readings and browse.
- Web: a full client with every member feature, plus the Admin pages (Invitations, Tags, Tag Suggestions, Users, Edition corrections) and the public blog.
- Sign-in is Google only, after an Admin has sent an Invitation. There are no passwords.
- Discord: one Shelf bot lives in the group's Guilds. It has fun features (slash commands, Reactions, Timed posts) switched on per Guild, Meeting posts for the book club, and Library commands for a User with a Discord link.

## Capabilities and Constraints

- Vocabulary follows `GLOSSARY.md`: User, Admin, Library, Edition, Library Item, Wishlist, Format, Reading, Reading status, Tag, Tag Suggestion, Blog Post, Reference, Poster. UI copy uses these terms, not their "avoid" synonyms.
- ISBN lookup takes up to about 8 s and answers `found`, `not_found` or `unavailable`. The UI must handle all three. A book that can't be found can be added as a manual Edition, and "try again" bypasses the 7-day miss cache. Looking up a book never adds it: adding to the Library is a separate, explicit step.
- Reading status (not started, reading, finished, abandoned) is derived from the Readings, never set by hand.
- Spoiler Tags are blurred for viewers. Another User's private Library looks like it doesn't exist (404). Admins cannot read private Libraries.
- A Library command answers in the channel, so people there who are not Users can read what it shows about visible Libraries. This is chosen knowingly. Notes are never shown, and a private Library is only ever shown to its owner.
- Covers are third-party URLs and are often missing, so a placeholder cover is a normal case, not an edge case. Shelf hosts no images, except the images Admins upload for Blog Posts (ADR 0005).
- The backend is a Rust API with a generated TS client, `@shelf/contract`. It runs on free tiers ($0/month), so cold starts and slow first responses happen.
- Undecided: the product name. "shelf" is a placeholder.

## Evidence on Hand

There are no real testimonials, user counts, press or blog content yet. Do not invent any. The domain spec is GitHub issue #1 and `GLOSSARY.md`.

## Product Principles

1. The shelf is the member's, not the platform's. Private by default, sharing is opt-in, and notes stay private.
2. Adding a book should be as easy as scanning it. Cataloguing must never feel like data entry.
3. Record what is actually on the shelf: exact Edition, Format, ownership and every Reading, including abandoned ones.
4. The product exists for the group, and reading should feel rewarding. Stats, goals and light gamification are welcome when they work for the member: they celebrate reading, they don't pressure it.
5. Be calm and trustworthy: no dark patterns, no engagement bait, no lock-in, and honest states when a lookup or the server is slow.

## Accessibility & Inclusion

- WCAG 2.2 AA on web and mobile.
- Bilingual French and English from day one. All copy is translatable, and layouts must tolerate French text running about 20–30% longer.
