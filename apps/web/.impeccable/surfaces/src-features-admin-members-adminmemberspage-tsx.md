---
version: 1
slug: 'src-features-admin-members-adminmemberspage-tsx'
primary_target: 'src/features/admin-members/AdminMembersPage.tsx'
related_targets: []
---

# Admin Members (issue #433)

Mode: operate. Audience: an Admin, inviting someone or removing a member.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.

## Decided with the maintainer (2026-12-30, "go" on the brief)

- One column: members as hairline rows by name, waiting invitations below, newest first. No table, search or count.
- "Invite" is the only filled button; with nobody waiting, the empty section holds it instead of the header.
- The invite dialog turns into the message to pass on, with "Copy message"; a waiting row copies the same message.
- A copy the browser refuses is said, and the message stays on screen to select.
- Removal asks first: deleted, kept, and that they can't sign in unless invited again.

## Direction contract

THESIS: A short register of who is in, and who is expected. Refuses a data table with filters and bulk actions.
OWN-WORLD: Paper ground, hairline rows, outline Admin mark, Playfair page and section headings, sage for Invite.
STORY: See who is in, invite and pass the message on, remove someone knowing what goes.
FIRST VIEWPORT: "Members" with Invite beside it, then the rows.
FORM: Single column of rows, seed: none (pinned). Pinned by "go".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
