---
version: 1
slug: 'src-features-series-seriespage-tsx'
primary_target: 'src/features/series/SeriesPage.tsx'
related_targets: ['src/features/author/AuthorPage.tsx']
---

# The Author and Series pages (issue #425)

Mode: operate. Audience: a member looking along an author's or a series' books, on phone and desktop equally.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- One column of rows, not shelves: a position gutter on Series, tomes at one position stacked.
- Your mark, or an outline Wishlist button, on the right of a row (below on phone). No terracotta.
- Rename turns the heading into a field; the language filter is a menu in the address.
- The list stays beside an opened book.

## Direction contract

THESIS: An author or a series read down in order, with where you stand on each line; refuses a second cover grid.
OWN-WORLD: Paper ground, cloth covers, Playfair titles, hairlines between tomes, sage for focus and links.
STORY: See the books in order, see which are yours, wishlist the next one, open one without losing the list.
FIRST VIEWPORT: Serif name, then the first rows: position, cover, title and facts, mark or Wishlist.
FORM: A single column of rows, seed: none (pinned). Pinned by "DESIGN.md is the visual world: no new directions" and "Rows. Ok".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
