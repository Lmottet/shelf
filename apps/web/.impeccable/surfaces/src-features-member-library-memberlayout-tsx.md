---
version: 1
slug: 'src-features-member-library-memberlayout-tsx'
primary_target: 'src/features/member-library/MemberLayout.tsx'
related_targets: []
---

# A member's Library (issue #424)

Mode: operate. Audience: a member looking through another's books, Wishlist and stats, read-only, on desktop and phone equally.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts, no telemetry.

## Decided with the maintainer (2026-12-29)

- Their name, then tabs: Library, Wishlist, Stats. A tab with nothing is not shown.
- Library: "Reading now" rows first, then the same shelves, search and filters as your own, with "not in my books" and no actions.
- While searching or filtering, their "Reading now" is hidden. With only Wishlist books but one being read, the Library tab still shows.
- Stats: the layout of your own Stats page, read-only. Opening a book keeps the list beside on desktop.

## Direction contract

THESIS: Their shelves look like yours, so nothing has to be learnt; refuses a second, table-like view of someone else.
OWN-WORLD: Paper ground, cloth covers on walnut ledges, Playfair titles, sage.
STORY: See what they are reading, look along their shelves, open a book with their copy.
FIRST VIEWPORT: Name and count, tabs, Reading now, the toolbar and the first shelf.
FORM: seed: none (pinned): "DESIGN.md is the visual world: no new directions"; approved brief: "the same shelves, search, filters as own".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
