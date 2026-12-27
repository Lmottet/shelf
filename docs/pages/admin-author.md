# Admin: an Author (`/admin/catalogue/authors/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Fix an Author: a wrong name, a duplicate, or one no book lists.

## How people reach it

From [Admin Authors](admin-authors.md) or [a book](admin-book.md) in Admin mode.

## Data, ranked

1. The name.
2. Their books: cover, title, year, language. They tell two Authors with the same name apart.

## Actions

- **Rename**, with a Save button. The new name shows on every book.
- **Merge into…** This Author is the duplicate: search for the one that stays. Choosing one shows
  its books, since two can have the same name. The confirmation names the Author that disappears,
  the one that stays and how many books move. Afterwards you are on the one that stays.
- **Delete**, only when no book lists them; otherwise the page offers to merge. It asks first: any
  Blog Post pointing to them loses that link.
- **Open** a [book](admin-book.md).

## States

- **A refused delete** (a book was added meanwhile) says why.
- **No such Author:** the shared "not found" page.

## In the address

Nothing but the Author.

## Endpoints

- `GET /authors/{id}`, `PATCH /authors/{id}`, `DELETE /authors/{id}`.
- `GET /authors?q=` and `POST /authors/{id}/merge`.
