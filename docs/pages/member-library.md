# A member's Library (`/libraries/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See what one member has, wants and has read, all read-only.

## How people reach it

Choosing a person on [The group](group.md). Your own id goes to [My library](library.md).

Three tabs, each with its own address, under the person's name: books (`/libraries/{id}`),
Wishlist (`/libraries/{id}/wishlist`) and stats (`/libraries/{id}/stats`). A tab with nothing in it
is not shown.

## Books

### Data, ranked

1. **The books they are reading**, whether owned, borrowed or on their Wishlist, with progress as
   on [The group](group.md).
2. **Their owned and borrowed books**, each with what [My library](library.md) shows: cover, title,
   Authors, Series, finished or stopped or progress, their rating, "lent" or "borrowed", Tags and
   Format. The owned and borrowed ones being read are in this list too.
3. **Which you also have or want:** "you have it" for a book you own or have borrowed, "on your
   Wishlist" otherwise.
4. **The count** of books, and how many match once you search or filter (principle 5).

Spoiler Tags stay blurred until you press them, as on [the book](book.md), in the Tag filter too.

### Search, sort and filters

As on [My library](library.md), with these differences:

- **Sorts:** recently added (the default), title, Author and their rating. There is no finish date
  sort: the API does not give that date for another member's books. Recently added is the order the
  API answers in, reversed, since these books carry no date of adding.
- **One more filter, "not in my books":** hides what you own or have borrowed, and keeps what is
  only on your Wishlist.
- The Tag filter offers the Tags on their books.

## Wishlist

The books on their Wishlist, as on [your Wishlist](wishlist.md), with its count, search and sorts,
the same "you have it" and "on your Wishlist" marks, and no actions.

## Stats

Their stats and Badges: the same year choice, figures, finished books and order as your own
[Stats page](stats.md), with their Reading goal. It is read-only: there is nothing to set, and no
quiet line. A finished book shows their rating. Empty parts are hidden (principle 4), and spoiler
Tags among the top Tags stay blurred until you press them. The tab is built once
[the API can list the books finished](https://github.com/Lmottet/shelf/issues/406).

The tab is not shown when they have no finished book and no Badge at all. While that is not known,
or if it cannot be found out, the tab stays.

## Actions

**Open** a book (a finished one on the stats tab included), which shows their copy
([the book](book.md), `?with=`), or a Series. Nothing on their Library changes
from here, and you add a book from its page.

## States

- **No book at all:** their name and one plain line.
- **Only a Wishlist:** `/libraries/{id}` shows the Wishlist tab.
- **The address of a tab with nothing in it:** one plain line, not "not found".
- **Nothing matches:** says so and offers to clear the search and filters.
- **No such Library:** the shared "not found" page.

## In the address

The tab, the search text, the filters, the sort and the year.

## Endpoints

- `GET /libraries/{id}`: the name and every book.
- `GET /me/library/items`: your books, for the marks and "not in my books".
- `GET /libraries/{id}/stats?year=` and `GET /libraries/{id}/badges`. The all-time stats and the
  Badges also say whether the stats tab is shown.
- Their finished books: [to build](https://github.com/Lmottet/shelf/issues/406).
