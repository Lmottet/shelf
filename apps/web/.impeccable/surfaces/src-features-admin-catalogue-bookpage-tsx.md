---
version: 1
slug: "src-features-admin-catalogue-bookpage-tsx"
primary_target: "src/features/admin-catalogue/BookPage.tsx"
related_targets: ["src/features/admin-catalogue/BooksPage.tsx"]
---

# Admin books pages (issue #403)

Mode: operate. Audience: an Admin at a desk correcting a book for everyone.
Source of behaviour: docs/pages/admin-books.md, admin-book.md, shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.
Extends the Admin catalogue of #431 (see the Authors and Series brief).

## Decided with the maintainer (2026-12-30)

- Series editing uses the dialog of the book page, opened from "Edit" or "Add to a series".
- The cover stands beside the form and previews the address as typed.
- Narrow, the cover sits small above the form.

## Direction contract

THESIS: One book on the bench: every stored field open, one Save. Refuses a data table and per-field editing.
OWN-WORLD: Paper ground, hairline rows, cloth covers, Playfair page and section headings, sage for Save and links.
STORY: Find the book, see what is wrong, correct it, save.
FIRST VIEWPORT: Title as heading, the cover beside the first fields.
FORM: A form in one column beside its cover, seed: none (pinned). Pinned by the answers above.
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
