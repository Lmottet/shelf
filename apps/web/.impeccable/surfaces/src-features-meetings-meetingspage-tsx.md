---
version: 1
slug: 'src-features-meetings-meetingspage-tsx'
primary_target: 'src/features/meetings/MeetingsPage.tsx'
related_targets: ['src/features/meetings/MeetingPage.tsx']
---

# Book club and Meeting pages (issue #426)

Mode: operate. Audience: a member, on a phone or desktop, checking when the club meets and what to read, and saying whether they are going.
Source of behaviour: docs/pages/meetings.md, meeting.md, shared.md. Frame: #417.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- One card per Meeting in one column, under "Upcoming" and "Past".
- A Meeting's page heading is its date; then time, place, your Answer, books, description, who is going.
- Going / Not going beside the facts on a card, below on a phone. No terracotta.
- Books are the book rows of the Author and Series pages. A date outside this year says the year.

## Direction contract

THESIS: The next evening, what to read for it, and your yes or no; refuses a calendar grid.
OWN-WORLD: Paper ground, card stock cards, Playfair page and book titles, dates in Inter, sage for the chosen Answer.
STORY: See when and where, say going or not, open the Meeting to prepare.
FIRST VIEWPORT: "Book club", "Upcoming", the soonest card with its date and the two Answer buttons.
FORM: A column of cards, seed: none (pinned). Pinned by "DESIGN.md is the visual world: no new directions" and "Cards for meetings".
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
