---
version: 1
slug: 'src-features-admin-catalogue-authorpage-tsx'
primary_target: 'src/features/admin-catalogue/AuthorPage.tsx'
related_targets:
  ['src/features/admin-catalogue/SeriesPage.tsx', 'src/features/admin-catalogue/AuthorsPage.tsx', 'src/features/admin-catalogue/SeriesListPage.tsx']
---

# Admin Authors and Series pages (issue #431)

Mode: operate. Audience: an Admin at a desk fixing a wrong name, a duplicate or an entry that should not exist.
Source of behaviour: docs/pages/admin-authors.md, admin-author.md, admin-series-list.md, admin-series.md, shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.

## Decided with the maintainer (2026-12-30)

- Lists: a search field and hairline rows of names.
- Detail: the saved name as heading, a name field always open with Save (the only filled button), compact book rows, then Merge into… and Delete, quiet, at the foot.
- Merge happens on the page (search, the chosen one's books); only the confirmation is a dialog.
- No "yours" marks or Wishlist buttons. Book links open the Admin book page (#403), with the list beside it.

## Direction contract

THESIS: A repair bench for one entry: what it is called, what hangs on it, and the two ways to remove it. Refuses a data table and a dashboard.
OWN-WORLD: Paper ground, hairline rows, small cloth covers, Playfair page and section headings, sage for Save and links, crimson only in a confirmation.
STORY: Find the entry, check its books, rename, merge or delete it knowing what moves.
FIRST VIEWPORT: Name as heading, name field with Save, then the first book rows.
FORM: Single column of rows, seed: none (pinned). Pinned by "Field always open (Recommended)" and "On the page (Recommended)".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
