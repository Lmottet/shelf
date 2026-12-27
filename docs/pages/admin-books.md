# Admin: books (`/admin/catalogue/books`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find a book to correct.

## How people reach it

The Catalogue place in Admin mode.

## Data, ranked

1. **Search** by title, Author or ISBN, over every book, those added by hand included.
2. For each result: cover, title, Authors, year, language, Format, ISBN, and whether it was added
   by hand.

Nothing says who has a book, nor that someone does.

## Actions

**Open** a book to [correct it](admin-book.md).

## States

- **Nothing typed yet:** the search field.
- **Nothing found:** says so.

## In the address

The search text.

## Endpoints

- [Admin search over all shared Editions](https://github.com/Lmottet/shelf/issues/316), which does
  not exist yet.
- Until then, `POST /editions/lookup`.

## API gaps

Without the search, the field takes an exact ISBN only. The lookup is the one members use: it can
save a book from a provider that Shelf did not have, and it is rate limited, so its states are those
of [adding a book](add-book.md). A book only Google Books knows is not in Shelf yet: the page says
so and saves nothing. Any other book is reached from its [Author](admin-author.md) or
[Series](admin-series.md).
