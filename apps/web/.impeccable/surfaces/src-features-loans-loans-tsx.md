---
version: 1
slug: 'src-features-loans-loans-tsx'
primary_target: 'src/features/loans/Loans.tsx'
related_targets: ['src/features/quotes/Quotes.tsx']
---

# Loans and Quotes (issue #422)

Mode: operate. Audience: members, on a phone or a desktop, doing quick upkeep: who has what, mark a return; find a passage and copy it.
Source of behaviour: the code, its tests and docs/pages/shared.md. Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, light and dark.
Brief agreed with the maintainer in chat.

## Direction contract

THESIS: Loans is a ledger of who has which book; Quotes is a reading column. Refuses shelves of covers for both.
OWN-WORLD: Paper ground, ruled rows, cloth covers, Playfair titles and passages, sage actions, no terracotta.
STORY: See what is out and press it returned; find a passage, reread it, copy it, open its book.
FIRST VIEWPORT: Frame header; title and tabs; search with "Lend a book" or sort; then the first rows or passage.
FORM: Compact rows and a passage column. seed: none (pinned): "DESIGN.md is the visual world: no new directions", "Ok as suggested".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
