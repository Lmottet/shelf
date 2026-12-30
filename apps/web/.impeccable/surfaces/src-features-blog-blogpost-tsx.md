---
version: 1
slug: 'src-features-blog-blogpost-tsx'
primary_target: 'src/features/blog/BlogPost.tsx'
related_targets: ['src/features/blog/BlogList.tsx']
---

# The public blog (issue #427), visual components

Mode: read. Audience: an outsider or a member, often on a phone from a shared link, finding a Post and reading it.
Source of behaviour: the code, its tests and docs/pages/shared.md. Not in the frame. Served later by the Worker (ADR 0013), with no JavaScript.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, plain links, no hydration.

## Decided with the maintainer (2026-12-29)

- This pass is the visual components only: no Worker, route, redirect, `cf` move or deploy change.
- Light header: "Hexbound" and a quiet "Sign in". No Proxy, no app navigation.
- One column, not a card grid; the Poster beside the text on desktop, above it on a phone.
- Post: Poster, title, facts and verdict, text in a reading measure, then unlinked References as rows.
- Dark mode follows the device through CSS only, with the page shell.

## Direction contract

THESIS: A club's reading notes, set to be read; refuses the magazine card grid.
OWN-WORLD: Paper ground, Playfair titles, hairlines, cloth covers, sage links, no terracotta.
STORY: Pick a Post by title and excerpt, read it, see the books it speaks of.
FIRST VIEWPORT: Header, "Blog", language links, then the first Post's title and excerpt.
FORM: A single column, seed: none (pinned). Pinned by "DESIGN.md is the visual world: no new directions" and "ok with design brief".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
