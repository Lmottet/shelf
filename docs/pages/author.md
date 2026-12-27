# An Author (`/authors/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See an Author's books, which of them are yours, and want another one.

## How people reach it

Choosing an Author's name on [the book](book.md). There is no list of Authors.

## Data, ranked

1. The Author's name.
2. **Their books**, by publication year (unknown last), then title: cover, title, year, language.
3. **Yours**, on each book you have: "you have it" (owned or borrowed) or "on your Wishlist", and
   finished, being read or stopped, in the words of [My library](library.md). Other books show
   nothing.

Nothing says who else has a book: that is on its page.

## Actions

- **Open** a book. On desktop it opens beside this list.
- **Wishlist**, in one press, on a book not in your Library. The row then says "on your Wishlist".
  Owning or borrowing it starts on the book page.

Renaming, merging and deleting are in [Admin mode](admin-author.md).

## States

- **No book:** the name and one line.
- **Your books fail to load:** the Author's books still show, with no marks and no "Wishlist".
- **No such Author**, a merged one included: the shared "not found" page.

## In the address

Nothing but the Author.

## Endpoints

- `GET /authors/{id}`: the name and the books.
- `GET /me/library/items`: the marks.
- `POST /me/library/items` for "Wishlist".
