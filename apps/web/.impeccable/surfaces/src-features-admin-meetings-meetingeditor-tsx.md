---
version: 1
slug: 'src-features-admin-meetings-meetingeditor-tsx'
primary_target: 'src/features/admin-meetings/MeetingEditor.tsx'
related_targets: []
---

# Admin Meetings (issue #429)

Mode: operate. Audience: an Admin at a desk, planning a Meeting, changing it, and recording who came.
Source of behaviour: docs/pages/admin-meetings.md, admin-meeting.md, shared.md. Frame: #417.
Constraints: DESIGN.md world at Admin density, WCAG 2.2 AA, fr and en, no toasts, no drawers, no terracotta.

## Decided with the maintainer (2026-12-30)

- List: compact rows, not the member cards; book names are plain text; the list stays beside an opened Meeting.
- Meeting: one column, the form, Save with who will be told under it, then Answers.
- Books and Series: one search field, a numbered list with up, down, remove; Add by ISBN opens in a new tab.
- Answers: every member once by name, three buttons Going / Not going / No answer.
- End: a time, plus an optional end date that stands for the start date when empty.

## Direction contract

THESIS: A working desk for one evening: the facts, who is told, who came. Refuses a calendar grid and a dashboard.
OWN-WORLD: Paper ground, hairline-ruled rows, Playfair page and section headings, Inter figures, sage for Save and the chosen Answer.
STORY: Plan or find a Meeting, save knowing who hears of it, record attendance one press a person.
FIRST VIEWPORT: "Meetings" with "New meeting" beside it, then Upcoming rows: date left, counts right.
FORM: Rows list and single-column form, seed: none (pinned). Pinned by "compact rows (my pick)" and "Reply go to take all three picks", answered "go".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
