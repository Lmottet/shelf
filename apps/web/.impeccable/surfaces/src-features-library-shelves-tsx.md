---
version: 1
slug: 'src-features-library-shelves-tsx'
primary_target: 'src/features/library/Shelves.tsx'
related_targets: []
---

# My library, Wishlist and the list beside a book (issue #418)

Mode: operate. Audience: members with 100-250 books who find one, pick what to read, enjoy the shelf, tidy up.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame routes and entries: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers.

## Decided with the maintainer (2026-12-31)

- A book being read has the timer (start or stop) and a menu under it; Finish, Pause and Resume are in the menu. A stop that asks something does it in a dialog.

## Direction contract

THESIS: Your books stand on shelves, facts written below; refuses the admin table and the shop grid.
OWN-WORLD: Paper ground, cloth covers, walnut ledges, Playfair titles, sage actions.
STORY: See the collection, narrow it, start or finish a book in one press, open one without losing the list.
FIRST VIEWPORT: Frame header; serif title with count; underlined tabs; search, sort, status, filters; shelves of 144px covers.
FORM: Books on shelves, position 3 of the ordered list, seed:453dfb940ade0ae8.
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
