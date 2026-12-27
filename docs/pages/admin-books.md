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

- Admin search over all shared Editions: [to build](https://github.com/Lmottet/shelf/issues/316).

## API needed first

[Admin search over all shared Editions](https://github.com/Lmottet/shelf/issues/316).
