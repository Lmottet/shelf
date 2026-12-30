---
version: 1
slug: 'src-features-stats-statspage-tsx'
primary_target: 'src/features/stats/StatsPage.tsx'
related_targets: []
---

# Stats (issue #423)

Mode: operate. Audience: a member looking back at a year of reading (about 15 to 35 books) and setting a goal, on phone or desktop.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417. Out of scope: the read-only stats tab of another member's Library.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts, no chart library.

## Decided with the maintainer (2026-12-29)

- From 1024px: goal, figures and chart, Streak, Badges, then "How you read" as cards in a left column; the books take the right, two per row.
- A phone reads one column in the page file's order, one book per row.
- "Books finished" and "Pages read" are the chart's switch.
- A Badge shows its name and date (and the year of a reached goal). Removing a goal asks nothing.
- Terracotta only on a reached goal.

## Direction contract

THESIS: The year on one side, the books that made it on the other; refuses the dashboard of metric tiles.
OWN-WORLD: Paper ground, card stock, cloth covers, Playfair headings and titles, sage bars.
STORY: See how far the year is, look back through the books, then what you earned and how you read.
FIRST VIEWPORT: "Stats" with the year choice; goal, figures and month chart left; newest month's books right.
FORM: Year beside books, position 3 of the ordered list, seed:b8dbd6b110562652.
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
