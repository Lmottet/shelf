# Admin: a book (`/admin/catalogue/books/{editionId}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Correct a book, for everyone.

## How people reach it

From [Admin books](admin-books.md), [an Author](admin-author.md) or [a Series](admin-series.md) in
Admin mode.

## Data, ranked

1. The fields of the book, filled in: title, Authors in order, Format, Length (pages, chapters and
   duration), year, language, address of the cover image, ISBN.
2. Its cover.
3. Its Series and Series positions.
4. Whether it was added by hand.

## Actions

- **Correct** the fields in one form, saved with one button.
  - **Authors** can be added, removed and reordered. Each is an existing one, suggested as you type,
    or a new name.
  - Anything but the title can be emptied, Format apart.
  - **ISBN** can be changed only on a book added by hand.
- **Series:** add, change or remove this book's Series and position, or create a Series, as on
  [the book](book.md). Each change saves on its own, outside the form.
- **Open** an Author or a Series of the book, in Admin mode.

A book cannot be merged with another or deleted.

## States

- **A refused save** says why by the field, or by the button: another book has this ISBN, for one.
- **No such book:** the shared "not found" page.

## In the address

Nothing but the book.

## Endpoints

- `GET /editions/{id}`, `PATCH /editions/{id}`.
- `GET /authors` for suggestions.
- `GET /series`, `POST /series`, `PUT` and `DELETE /editions/{id}/series/{series_id}`.
