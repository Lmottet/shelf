# A Meeting (`/meetings/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Prepare for a Meeting: when and where it is, what to read, and who is coming.

## How people reach it

From [Book club](meetings.md), [Home](home.md), a notification or a Meeting post in Discord.

## Data, ranked

1. Date, start time and end time if there is one, in Paris time. A cancelled Meeting says so here.
2. Place, link, or both.
3. Your Answer.
4. **The books and Series it discusses,** in order. For each book: cover, title and Authors, and on
   one you have, what the [Series page](series.md) shows: "you have it" or "on your Wishlist", and
   finished, being read or stopped. A Series shows its name only.
5. The description.
6. **Who is going and who is not,** by name, and how many haven't answered. An Answer an Admin set
   says so.

Those who haven't answered are never named here, an Admin looking included.

## Actions

- **Answer,** going or not going, saved at once, until the Meeting starts. It can be changed, not
  withdrawn. After the start your Answer is only shown.
- **Open** the link, a book or a Series.
- **Wishlist,** in one press, on a book not in your Library.

## States

- **No book, description, place or link:** that part is absent.
- **Cancelled:** everything stays readable, with no way to answer.
- **Started or past:** the same page and the same wording, without the choice.
- **Refused Answer:** the choice flips back, says why, and the page refreshes.
- **Your books fail to load:** the Meeting still shows, with no marks and no "Wishlist".
- **No such Meeting,** a deleted one included: the shared "not found" page.

## In the address

Nothing but the Meeting.

## Endpoints

- `GET /meetings/{id}`. It sends an Admin the names of those who haven't answered: this page
  ignores them.
- `PUT /meetings/{id}/answer`.
- `GET /me/library/items`: the marks.
- `POST /me/library/items` for "Wishlist".
