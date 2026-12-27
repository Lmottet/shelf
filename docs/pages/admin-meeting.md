# Admin: a Meeting (`/admin/meetings/new`, `/admin/meetings/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Announce a Meeting, change it, call it off, and record who is coming or came.

## How people reach it

From [Admin Meetings](admin-meetings.md): "New Meeting", or choosing one.

## Data, ranked

1. **The Meeting,** as one form: date and start time (both required), end, place, link, books and
   Series, description. Times are entered in Paris time, wherever the Admin is.
2. **Answers** (not on `new`): how many are going, not going and haven't answered, then every
   member once, by name, set to going, not going or no answer. One an Admin set says so.

## Actions

- **Save** the form with one button. There are no drafts: saving a new Meeting announces it, and
  then shows its page. A past date is accepted, to record a gathering after the fact.
- **Books and Series:** search books by title, Author or ISBN, those added by hand included, and
  Series by name. Up to 10 in all, in the order the Admin puts them.
- **Set a member's Answer,** saved at once, also after the start, to record who came. Nobody is
  notified, and nothing asks for confirmation.
- **Cancel the Meeting,** offered while it is upcoming. The confirmation says it is final, that the
  Meeting stays in the history and, before the start, that people are told.
- **Delete** it. The confirmation names the Meeting by its date and says it goes for good, with
  everyone's Answers, and that nobody is told. On a Meeting still to start and not cancelled, it
  also says to cancel instead if the Meeting is off.

## What the form says by its button

- **A new Meeting still to start:** saving tells the group.
- **A saved Meeting still to start:** a new date, time, place or link is told to the group. Changes
  to the end, the books or the description are not. Answers are kept.
- **A start in the past:** nobody is told.

## States

- **A refused save** says why by the field (an end before the start, a link that is not a web
  address), or by the button.
- **Cancelled:** the Meeting and its Answers are read-only, and only "Delete" remains.
- **Cancelled meanwhile:** a save or an Answer is refused and says so, and the page refreshes.
- **No such Meeting:** the shared "not found" page.

## In the address

Nothing but the Meeting.

## Endpoints

- `GET /meetings/{id}`: the Meeting, and every member in one of its three lists.
- `POST /meetings`, `PATCH /meetings/{id}`.
- `POST /meetings/{id}/cancel`, `DELETE /meetings/{id}`.
- `PUT` and `DELETE /meetings/{id}/answers/{user_id}`.
- [Admin search over all shared Editions](https://github.com/Lmottet/shelf/issues/316), which does
  not exist yet, and `GET /series` for suggestions.

## API gaps

- The books and Series picker waits for the search and is built once, in its final form
  ([#402](https://github.com/Lmottet/shelf/issues/402)). Until then the form has no such field and
  sends no `references`; the rest of the page does not wait.
- The search only covers books Shelf already has. One it doesn't is looked up by ISBN on
  [Add](add-book.md), which saves it without adding it to anyone's Library.
