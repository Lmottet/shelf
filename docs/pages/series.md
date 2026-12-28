# A Series (`/series/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See a Series in order, where you are in it, and want the next book.

## How people reach it

Choosing a Series on a book, wherever it is shown. There is no list of Series.

## Data, ranked

1. The Series name.
2. **Its books**, by Series position, the ones without a position last. Books at the same position
   are one tome and stay together. For each: the position (its printed label when there is one),
   cover, title, Authors, year, language and Format.
3. **Yours**, on each book you have: "you have it" (owned or borrowed) or "on your Wishlist", and
   finished, being read or stopped, in the words of [My library](library.md). Other books show
   nothing.

There is no count of the tomes you have: Hexbound only knows the books someone has looked up, so the
total would often be wrong. Nothing says who else has a book: that is on its page.

## Actions

- **Open** a book. On desktop it opens beside this list.
- **Wishlist**, in one press, on a book not in your Library. The row then says "on your Wishlist".
  Owning or borrowing it starts on the book page.
- **Rename** the Series, for everyone, with a Save button.
- **Filter by language.** Every language shows by default. The filter is offered only when the
  Series has more than one, and hides books whose language is unknown.

A book's Series and position are set on [the book](book.md). Merging and deleting are in
[Admin mode](admin-series.md).

## States

- **No book:** the name and one line.
- **Your books fail to load:** the Series still shows, with no marks and no "Wishlist".
- **No such Series**, a merged or deleted one included: the shared "not found" page.

## In the address

The language filter.

## Endpoints

- `GET /series/{id}`: the name and the books. The language filter runs in the browser.
- `GET /me/library/items`: the marks.
- `POST /me/library/items` for "Wishlist".
- `PATCH /series/{id}` to rename.
