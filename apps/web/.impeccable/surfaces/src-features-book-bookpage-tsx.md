---
version: 1
slug: 'src-features-book-bookpage-tsx'
primary_target: 'src/features/book/BookPage.tsx'
related_targets: []
---

# The book page (issue #421)

Mode: operate. Audience: a member looking at or updating one book, on phone and desktop equally.
Source of behaviour: docs/pages/book.md, shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- One column in the page file's order on phone and desktop, so that it fits beside the list.
- "Your copy" puts the next action first; then Tags, Quotes, notes, Readings and past Loans; an empty one is a one-line offer.
- Someone else's copy takes the place of yours, read-only, headed with their name, with a way back.
- "Full view" goes straight back to the list; a list may hold entries from any Edition, each marked alone.
- Borrowing "from whom" is shared with adding a book.

## Direction contract

THESIS: One book and everything yours about it, read down like a catalogue card; refuses a dashboard of panels.
OWN-WORLD: Paper ground, cloth covers, Playfair titles and quotes, sage for the one action, hairlines between entries.
STORY: See which book, see where you are, do the next thing, then what you kept and who else has it.
FIRST VIEWPORT: Large cover beside title and authors; "Your copy" with status, progress and the next action.
FORM: A single column, seed: none (pinned). Pinned by "DESIGN.md is the visual world: no new directions" and "go with suggested on design".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
