# Stats (`/stats`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See how your reading year is going, remember what you read, and set yourself a Reading goal.

## How people reach it

The navigation, and the numbers on [Home](home.md). A member's stats are a tab of
[their Library](member-library.md).

## The year

The page opens on the current year. You can choose any year with a Reading or a Progress entry, or
"all time". The current year is always offered, even before anything happens in it.

The choice applies to the goal, the figures and the books. The Streak and the Badges cover your
whole history, whatever is chosen.

## Data, ranked

1. **The Reading goal** of the year, when there is one: how far you are out of the target, in books
   or pages, and the day you reached it. Nothing says you are behind or ahead. "All time" has no
   goal.
2. **Books finished and pages read** in the year, with one chart by month that switches between the
   two. It starts on the goal's unit, or books when there is no goal. "All time" has the two
   figures and no chart. When some finished books have no page count, one plain line under the pages
   says how many are left out, because it explains why the figure looks short (principle 5).
3. **The books you finished:** cover, title, Authors, finish date and your rating, newest first,
   grouped by month, or by year for "all time". There is one entry per Reading, so a re-read appears
   again. A Reading finished with no date shows only under "all time", in a last group. Choosing a month in the chart does not filter the list.
4. **The Streak:** the current one, only while it is alive, and your longest one as a record.
   A broken Streak is never mentioned.
5. **Badges** you have earned, newest first, each with its name, what earned it and its date. There
   are none to unlock: a Badge you haven't earned is not shown. A Badge the app doesn't know is left
   out.
6. **How you read:**
   - the split of finished books by Format, only when more than one Format appears;
   - the ten Tags most found on them, as plain figures and not links;
   - your average rating of them;
   - how many Loans you gave to other members, only above zero.

The number of stopped books is not shown. What you logged in one still counts in pages read and the
Streak.

**Quiet lines** (principle 3), for something dated today or yesterday, each shown once beside what
it is about: a reached Reading goal and a new Badge. The goal's Badge adds no second line. The
browser's memory of lines already shown is shared with [Home](home.md).

## Actions

- **Set, change or remove the Reading goal** of the year shown, in a small dialog: books or pages,
  and a target. With no goal for the current year, the page offers "Set a goal" (principle 4). A
  past year has only a discreet way to add one. Nothing carries over from the year before.
- **Choose** the year, and books or pages on the chart.
- **Open** a finished book.

## States

- **Never finished a book:** one warm line and a link to My library, in place of the books. Pages
  read and the chart still show when there are some, as do the goal and any Streak or Badge.
- **A year with nothing finished:** its goal, and one plain line in place of the books. Pages read
  and the chart still show when there are some.
- **No current Streak and no record, or no Badge:** that part is not shown.
- **A refused goal** (a target out of bounds): said under the field.
- **The figures, the books and the Streak with its Badges** load and fail on their own.

## In the address

The year, or "all time". No year means the current one, and so does one that isn't valid.

## Endpoints

- `GET /me/library/stats?year=`: the goal, figures, months, Formats, Tags, rating, Loans given and
  the years to offer.
- `GET /me/library/badges`: the Streak and Badges.
- `PUT /me/reading-goals/{year}` and `DELETE /me/reading-goals/{year}`.
- The finished books: [to build](https://github.com/Lmottet/shelf/issues/406).

## API needed first

- [List the books finished in a year](https://github.com/Lmottet/shelf/issues/406).
- [A finished or stopped Reading with no date](https://github.com/Lmottet/shelf/issues/396).
