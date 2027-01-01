---
version: 1
slug: 'src-features-book-bookpage-tsx'
primary_target: 'src/features/book/BookPage.tsx'
related_targets: []
---

# The book page (issue #421)

Mode: operate. Audience: a member looking at or updating one book, on phone and desktop equally.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- Chosen among three prototypes (2026-12-30): a rail with the cover and "Who has it", beside the identity and your copy; one column on a phone, "Who has it" last.
- One thing to do leads; the rest is in an "Actions" menu. A part with nothing in it is only its add button.
- Someone else's copy takes the place of yours, read-only, headed with their name, with a way back.
- "Back to the list" goes straight back to the list; a list may hold entries from any Edition, each marked alone.
- Borrowing "from whom" is shared with adding a book.

## Decided with the maintainer (2026-12-31)

- Above someone else's copy: your copy and a link to it, or, with none, "You don't have it" and the three ways to add it. No "Back to yours".
- Their section is named for what they have: a copy, a borrowed book or a wish.
- The book being read: the position field, then Start timer and Finish on the same row where there is room, under it on a phone. Finish follows the landing page: quiet, and in the reading's menu while the timer runs. Rating keeps its own row.

## Decided with the maintainer (2027-01-01)

- On a phone, "Actions" stands at the right of the way back, not under the book's facts.
- On a phone, a Reading that ended reads status and its date, then rating, then what to do next.
- The Tag picker lists every Tag, ticked where attached, and a press toggles it; the removable pills are hidden while it is open, and a phone's keyboard stays closed.

## Direction contract

THESIS: One book, one next thing to do; refuses a toolbar of every action.
OWN-WORLD: Paper ground, cloth covers, Playfair titles and quotes, sage for the one action, hairlines between entries.
STORY: See which book, see where you are, do the next thing, then what you kept and who else has it.
FIRST VIEWPORT: Cover in the rail; title, authors, series and facts together; Actions; status and the next action.
FORM: Rail and content, seed: none (pinned). Pinned by "i think B is not bad".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
