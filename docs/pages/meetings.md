# Book club (`/meetings`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See when the book club meets, what it reads, and say whether you are going.

## How people reach it

"Book club" in the navigation.

## Upcoming and past

A Meeting is upcoming until it ends or, with no end time, until the end of that day, as on
[Home](home.md). The API lists one as past from the moment it starts, so the page regroups them.
Dates and times are Paris time, wherever you are.

## Data, ranked

1. **Upcoming Meetings,** soonest first. For each: date and time, place or link, the books and
   Series it discusses (by title or name), how many are going and your Answer.
2. **Past Meetings,** newest first, with the same facts.

A cancelled Meeting stays at its date, marked as cancelled.

## Actions

- **Answer** an upcoming Meeting from the list, going or not going, saved at once, until it starts.
  After that your Answer is only shown.
- **Open** a [Meeting](meeting.md). On desktop it opens beside the list.

## States

- **Nothing upcoming:** one warm line, above the past Meetings if there are any.
- **Refused Answer** (it has started or was cancelled meanwhile): the choice flips back and says
  why, and the list refreshes.

## In the address

Nothing. There is no search, filter or sort.

## Endpoints

- `GET /meetings`.
- `PUT /meetings/{id}/answer`.
