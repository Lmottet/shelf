---
version: 1
slug: 'src-features-admin-blog-posteditor-tsx'
primary_target: 'src/features/admin-blog/PostEditor.tsx'
related_targets: ['src/features/admin-blog/AdminBlogPage.tsx']
---

# Admin blog and Post editor (issue #430)

Mode: operate. Audience: an Admin at a desk, writing for an evening.
Source of behaviour: docs/pages/admin-blog.md, admin-post.md, shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.

## Decided with the maintainer (2026-12-30)

- Editor wider than the frame's column (`data-wide-page`); Proxy then sits at the end of the page.
- What goes with a Post is a section under the writing area, not a side column.
- Leaving with unsaved changes still asks, saying the browser keeps a copy.

## Direction contract

THESIS: A writing desk: the text, and beside it the page readers will get. Refuses a CMS dashboard with side panels.
OWN-WORLD: Paper ground, hairline rows, Playfair titles, mono source text, sage for Save.
STORY: Find or start a Post, write and see it as published, save, publish knowing what that fixes.
FIRST VIEWPORT: Back link, title and status, the sticky Save and Publish bar, title field, text left and preview right.
FORM: Two panes then one column of details, seed: none (pinned). Pinned by the page file and the brief answered "go".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
