---
version: 1
slug: 'src-features-group-grouppage-tsx'
primary_target: 'src/features/group/GroupPage.tsx'
related_targets: []
---

# The group (issue #424)

Mode: operate. Audience: a member asking "does anyone have this?" or looking at what the others read, on desktop and phone equally.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts, no telemetry.

## Decided with the maintainer (2026-12-29)

- Search on top; its results take the place of everything below: one row per book with cover, title, authors and owners.
- "Reading now" grouped by person, small covers and progress bars, no shelves. "Members" is plain names, alphabetical.
- Phone stacks in that order; desktop has Reading now wide and Members narrow beside it.
- Search results and Reading now carry "you have it" / "on your Wishlist" and your reading status.

## Direction contract

THESIS: The page answers one question first, who has this book; refuses a member directory.
OWN-WORLD: Paper ground, cloth covers, Playfair titles, sage progress, no terracotta.
STORY: Ask for a book, see who has it; otherwise see what the others are reading and visit them.
FIRST VIEWPORT: Heading, wide search field, then Reading now beside the Members list.
FORM: seed: none (pinned): "DESIGN.md is the visual world: no new directions"; approved brief: "search on top; results replace everything below".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
