# My library (`/library`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find your way in your own books, owned and borrowed, and start or finish one.

## How people reach it

The navigation, and the link on Home when no book is being read. The other tabs of My library are
[Wishlist](wishlist.md), Loans and Quotes.

## Data, ranked

A flat list of the owned and borrowed books, with no grouping or collapsing by Series. A borrowed
book stays after it goes back. For each:

1. Cover, title, Authors.
2. Series and Series position.
3. Where you are with it: being read (with progress, as on Home), finished or stopped. A book not
   started shows nothing.
4. Your rating.
5. "Lent" or "borrowed".
6. Tags and Format.

Nothing flags missing data (principle 4).

**The count** of books, and how many match once you search or filter (principle 5).

## Search, sort and filters

- **Search** matches title, Author and Series names, ignoring case and accents. It does not match
  notes or the ISBN.
- **Sorts:** recently added (the default), title, Author (each Series in position order), your
  rating. The API gives each Author one name, so the Author sort goes by the last word of the first
  Author's name, which gets surnames of several words wrong.
- **Filters:**
  - Reading status: not started, reading, finished, stopped;
  - owned or borrowed;
  - lent out;
  - Tags, Moods included, offering only those on your books;
  - Format.
- Each filter narrows the list. Within Reading status or Format, several choices widen it. Several
  Tags narrow it: a book must carry all of them.

There is no filter by rating, Author, Series or language.

## Actions

- **Open** a book or a Series. "Add" is in the navigation.
- **Start** a book not started yet, in one press, dated today. When the Edition's Length is
  unknown, it first asks for the page count, chapter count or duration in a small dialog that can
  be skipped (principles 4 and 8).
- **Finish** a book being read in one press, dated today, then offer the rating, as on Home.

A book you start or finish stays where it is until you leave the page or change the search,
filters or sort, even when it no longer matches.

Re-reading, stopping, rating at any other time, Tags, lending and removing are on the book page.
Logging progress is on Home and the book page.

## States

- **No owned or borrowed book:** one warm line and "Add a book".
- **Nothing matches:** says so and offers to clear the search and filters.

## In the address

The search text, the filters and the sort.

## Endpoints

- `GET /me/library/items`: everything shown. Search, sorts and filters run in the browser.
- `POST /me/library/items/{id}/readings` to start, with today's date and the Length if given.
- `GET /me/library/items/{id}/readings` to find the Reading to finish, then
  `PATCH /me/library/items/{id}/readings/{reading_id}`.
- `PATCH /me/library/items/{id}` (rating).

## API gaps

Sorting by when you finished a book needs the Reading's dates, which the items don't carry
([The current Reading on your own Library Items](https://github.com/Lmottet/shelf/issues/382)). The
sort is left out until then.
