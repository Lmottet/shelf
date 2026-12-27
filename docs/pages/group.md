# The group (`/group`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See who has a book, what the others are reading, and get to their Libraries.

## How people reach it

The navigation.

## Data, ranked

1. **Search** ("does anyone have this?") by title, Author or ISBN. For each book found: cover,
   title, Authors, and who owns it, with "lent" where it applies. Your own books are included.
2. **Reading now** (principle 6): the other members who have an open Reading, the most recently
   active first, without dates. You are not listed: your books are on [Home](home.md). For each
   person, their name and every book they are reading: cover, title, Authors, and the percentage.
   With no percentage, where they are as they logged it (a page, a chapter, time left), and with
   nothing logged, the book alone.
3. **Members:** every other member by name, in alphabetical order, with no counts or covers. A
   member with an empty Library is listed. Someone who has not chosen a name yet is not.

Search results take the place of reading now and the members, sorted by title.

## Actions

- **Open** a book. From reading now, it opens with that person's copy
  ([the book](book.md), `?with=`).
- **Open an owner** in a search result: the book with their copy.
- **Open a person** in reading now or in the members: [their Library](member-library.md).

Adding a book you found is done on its page.

## States

- **Nobody is reading:** reading now is not shown.
- **No other member:** one line.
- **Nothing found:** says so and offers to clear the search.
- **Search, reading now and the members** load and fail on their own.

## In the address

The search text.

## Endpoints

- `GET /libraries`: the members and their names.
- [Search the books of the group](https://github.com/Lmottet/shelf/issues/314) and
  [what the group is reading now](https://github.com/Lmottet/shelf/issues/315), which do not exist
  yet.

## API gaps

Search and reading now have no endpoint. Both should be built before this page. Without them, the
page is the members alone, with no search field: the browser does not imitate either by reading
every Library.
