# Admin: Meetings (`/admin/meetings`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find a Meeting to run, or plan the next one.

## How people reach it

The Meetings place in Admin mode, where `/admin` leads.

## Data, ranked

1. **Upcoming Meetings,** soonest first, then **past ones,** newest first, grouped as on
   [Book club](meetings.md). For each: date and time, place or link, the books and Series, how many
   are going, not going and haven't answered.

A cancelled Meeting stays at its date, marked as cancelled.

## Actions

- **New Meeting.**
- **Open** a [Meeting](admin-meeting.md). On desktop it opens beside the list.

Nobody answers from this list.

## States

- **No Meeting yet:** says so, with "New Meeting".

## In the address

Nothing.

## Endpoints

- `GET /meetings`.
