# My library (`/library`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find your way in your own books, owned and borrowed, and start or finish one.

## How people reach it

The navigation, and the link on Home when no book is being read. The other tabs of My library are
[Wishlist](wishlist.md), [Loans](loans.md) and [Quotes](quotes.md).

## Data, ranked

A flat list of the owned and borrowed books, with no grouping or collapsing by Series. A borrowed
book stays after it goes back. For each:

1. Cover, title, Authors.
2. Series and Series position.
3. Where you are with it: being read (with progress, as on Home), finished or stopped. A book not
   started shows nothing.
4. Your rating.
5. "Lent" or "borrowed".
6. Tags, and the Format when it is not paper.

Nothing flags missing data (principle 4).

**The count** of books, and how many match once you search or filter (principle 5).

## Search, sort and filters

- **Search** matches title, Author and Series names, ignoring case, accents, apostrophes and the
  dots of initials. It does not match notes or the ISBN.
- **Sorts:** recently added (the default), title, Author (each Series in position order), your
  rating, finish date (that of the current Reading, so a book being re-read has none). The API
  gives each Author one name, so the Author sort goes by the last word of the first Author's name,
  which gets surnames of several words wrong. A Series stays together, under the first Author most
  of its books name.
- **Filters:**
  - Reading status: not started, reading, finished, stopped;
  - owned or borrowed;
  - lent out;
  - Tags, Moods included, offering only those on your books;
  - Format.
- Each filter narrows the list. Within Reading status or Format, several choices widen it. Several
  Tags narrow it: a book must carry all of them.

There is no filter by rating, Author, Series or language.

The finish date shows on the books while they are sorted by it. A sort with nothing to go by (no
rating, no finished book) says so.

How many match shows above the books, and a change of search, filters or sort made while further
down brings their start back up. Each choice in a menu says how many books it has within the search and the other filters.

While a book is being read, one press shows only those (the "reading" status filter).

## Actions

- **Open** a book, a Series or an Author. "Add" is beside the title.
- **Start** a book not started yet, in one press, dated today. The button is an icon. When the
  Edition's Length is unknown, the book just started offers to add the page count, chapter count or
  duration (principles 4 and 8).
- **Finish** a book being read in one press, dated today, then offer the rating, as on Home.
- **Log progress** and **Stop** are in the menu beside Finish. Logging the last page asks "Finished?".
- **Undo** a Finish or a Stop made here.

A book you start or finish stays where it is until you leave the page or change the search,
filters or sort, even when it no longer matches.

Re-reading, rating at any other time, Tags, lending and removing are on the book page.

## States

- **No owned or borrowed book:** one warm line and "Add a book".
- **Nothing matches:** says so and offers to clear the search and filters.

## In the address

The search text, the filters and the sort.

## Endpoints

Search, sorts and filters run in the browser, over `GET /me/library/items`. Starting a Reading sends
today's date. A Length added after goes to `POST /editions/{id}/length`.
