---
version: 1
slug: 'src-features-admin-catalogue-tagspage-tsx'
primary_target: 'src/features/admin-catalogue/TagsPage.tsx'
related_targets: ['src/features/admin-catalogue/SuggestionsPage.tsx', 'src/features/admin-catalogue/TagDialog.tsx']
---

# Admin Tags and Tag Suggestions (issue #432)

Mode: operate. Audience: an Admin at a desk, keeping the Tag list and clearing Suggestions.
Source of behaviour: docs/pages/admin-tags.md, admin-tag-suggestions.md, shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.

## Decided with the maintainer (2026-12-30, "go" on the brief)

- Tags: one column of compact rows (colour dot, name, Spoiler mark, Edit, Delete); Moods apart; "New tag" the only filled button.
- One dialog for add, edit and accept: name, colour, Spoiler and Mood switches.
- Colour: ten preset swatches plus "Other colour"; a new or accepted Tag starts on the first.
- Suggestions: oldest first, Accept outlined, Reject plain; "already decided" above the list, by name.
- The waiting count is on the Suggestions tab only, nothing at zero.

## Direction contract

THESIS: A short list kept tidy and a queue cleared one press at a time. Refuses a data table and a card grid.
OWN-WORLD: Paper ground, hairline rows, round cloth-toned swatches, Playfair section headings, sage for the one filled button.
STORY: See the Tags, add or fix one, say yes or no to what members ask.
FIRST VIEWPORT: Catalogue tabs with the count, "New tag", then the rows.
FORM: Single column of rows, seed: none (pinned). Pinned by "go".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
