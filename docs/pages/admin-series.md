# Admin: a Series (`/admin/catalogue/series/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Fix a Series: a wrong name, a duplicate, or one that should not exist.

## How people reach it

From [Admin Series](admin-series-list.md) or [a book](admin-book.md) in Admin mode.

## Data, ranked

1. The name.
2. Its books by position, as on [a Series](series.md): position, cover, title, Authors, year,
   language and Format. They tell two Series with the same name apart.

## Actions

- **Rename**, with a Save button.
- **Merge into…** This Series is the duplicate: search for the one that stays. Choosing one shows
  its books, since two can have the same name. The confirmation names the Series that disappears,
  the one that stays and how many books move. They keep their position, and one that was in both
  keeps its position in the one that stays. Afterwards you are on the one that stays.
- **Delete.** It asks first: its books stay but lose their place in it, and any Blog Post or Meeting
  pointing to it loses that link.
- **Open** a [book](admin-book.md), where its position is changed.

## States

- **No book:** the name and one line.
- **No such Series:** the shared "not found" page.

## In the address

Nothing but the Series.

## Endpoints

- `GET /series/{id}`, `PATCH /series/{id}`, `DELETE /series/{id}`.
- `GET /series?q=` and `POST /series/{id}/merge`.
