# Home (`/`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Log where you are in the books you're reading, see when the book club meets next, and see how your
own reading is going.

## How people reach it

The navigation, signing in, and the link on the "not found" page. Signed out, `/` is as [Blog](blog.md), "How people reach it", says.

## Data, ranked

1. **The books you're reading:** every book with an open Reading, whether owned, borrowed or on the
   Wishlist, with no limit. For each, its cover, title, Authors and where you are (page, chapter or
   time left, and the percentage when the Length is known). The one most recently logged or started
   comes first. An unknown Length is not flagged and not asked for (principle 4). A book with its
   timer running also says since when, and for how long.
2. **The next Meeting:** date and time, place or link, the books it discusses, who is going (by
   name) and your Answer. It stays until it ends or, with no end time, until the end of that day. A
   cancelled one shows as cancelled for just as long, with the next one that isn't cancelled after
   it.
3. **At most two numbers** (principle 5): this year's Reading goal progress if a goal is set, and
   the Streak if it is alive.

**Quiet lines** ([shared](shared.md)), for a finished book (with its rating), a new Badge and a
reached Reading goal. Home has no "reading now" from the group (that is The group) and no Loans.

## Actions

- **Log progress** in place: type the page, the chapter, or the time left in hours and minutes, and
  confirm. It is dated today. To fix a typo, type the right value again. Past dates, history and
  removing an entry are on the book page.
- **Start timer** on a book being read, in one press, then **Pause** and **Resume**, which ask for
  nothing. Paused time is not reading time.
- **Stop timer** asks where you are (page, chapter or time left), prefilled with where the book
  stands, and is confirmed. The timer ends when Stop was pressed, or where it was paused; left
  unconfirmed, it goes on. The position is logged as progress. Once stopped, how long was read is
  said, with "Fix the times" (start and end, on the club's clock).
- **One timer at a time,** running or paused: starting while another is asks first, with that book's
  position, then stops it. Nothing but a press stops it, or ending its Reading. A timer stopped by
  starting another is corrected in that book's reading times. A timer over 24 hours old, pauses
  included, is no longer paused or resumed; if running, it asks for its end before it stops, or can
  be discarded.
- **A timer on a book that is not among those being read** is shown above the books, with the
  book's title, so that it can be stopped.
- **Finish** a book in one press, dated today, with no confirmation. **Stop** is in the card's
  menu beside it.
- **After the last page or chapter, or no time left,** the entry is saved and the book asks
  "Finished?", answered in one press. Ignoring it changes nothing: logging never finishes a
  Reading.
- **Undo** a Finish or a Stop made here, with the link beside the line that says it.
- **After finishing or stopping,** the book stays where it was until you leave Home, with the finished line and
  its rating, saved at once. A book finished elsewhere gets the same line and rating on your next
  visit.
- **Answer** the Meeting, going or not going, saved at once, until it starts. After that your Answer
  is only shown.
- **Open** a book, a Series or the Meeting. The numbers lead to Stats.

## States

- **Empty Library:** one warm line and "Add a book", in place of the books being read.
- **Books, but none being read:** one line and a link to My library, where a Reading is started
  (there or on the book page).
- **No upcoming Meeting:** nothing is shown for it.
- **No number to show:** nothing is shown, with no suggestion to set a goal and no word about a
  broken Streak.
- **Refused progress** (past the Length, for one): said under the field.
- **The books, the Meeting and the numbers** load and fail on their own.

## In the address

Nothing.

## Endpoints

- `GET /me/library/items`.
- `GET /me/sittings/running`, and under a Reading `POST .../sittings/start`, `POST
.../sittings/{sitting_id}/stop` and `PATCH .../sittings/{sitting_id}`.
- `POST /me/library/items/{id}/readings/{reading_id}/progress`,
  `PATCH /me/library/items/{id}/readings/{reading_id}`, `PATCH /me/library/items/{id}` (rating).
- `GET /meetings`, `GET /meetings/{id}` (names), `PUT /meetings/{id}/answer`.
- `GET /me/library/stats?year=` (the goal), `GET /me/library/badges` (the Streak and Badges).
