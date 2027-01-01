---
version: 1
slug: 'src-features-add-book-addbookpage-tsx'
primary_target: 'src/features/add-book/AddBookPage.tsx'
related_targets: []
---

# Adding a book (issue #420)

Mode: operate. Audience: a member adding one book or a pile, on desktop and phone equally.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417. Out of scope: camera scan (comes later, leave room beside the ISBN field), Proxy.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- One centred column: ISBN field, "by hand" link, the looked-up book large with its three choices, then "Just added".
- Owned is the one sage action; wishlist and borrowed quieter beside it.
- Lookup states take the book's place; "not a valid ISBN" sits under the field.
- "Just added" is one shelf of covers, newest first, a pill saying how each was added, scrolling sideways.
- "Who lent it?" is asked in a dialog before a borrowed book is added (docs/pages/shared.md); one whose Loan was refused keeps "Who lent it?" on the shelf, its form under it.
- By hand: one narrow form, matching books under the title; language is a dropdown, empty by default.
- "Too many lookups" says how long: the API exposes Retry-After and ApiError carries it.

## Direction contract

THESIS: The book in your hand fills the page until you say what it is to you; refuses the data-entry form.
OWN-WORLD: Paper ground, cloth covers, Playfair titles, one sage action, the walnut ledge.
STORY: Give the ISBN, check the book, press once, give the next; the shelf fills.
FIRST VIEWPORT: Heading and wide ISBN field; a large cover beside title, authors and three choices; the shelf of just added.
FORM: The book in front, position 5 of the ordered list, seed:34d663afd631ca63.
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
