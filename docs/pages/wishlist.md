# Wishlist (`/library/wishlist`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See the books you want, and mark one as yours once you have it.

## How people reach it

A tab of [My library](library.md).

## Data, ranked

For each book on the Wishlist:

1. Cover, title, Authors.
2. Series and Series position.
3. Anything already recorded on it, shown as in My library: where you are with it, your rating and
   Tags.
4. The Format when it is not paper.

**The count** of books, and how many match once you search (principle 5).

The list does not say who in the group owns a book: that is on the book page.

## Search and sort

- **Search** as in [My library](library.md).
- **Sorts:** recently added (the default), title.
- No filters.

## Actions

- **Open** a book or a Series. "Add" is beside the title.
- **Got it**, in one press: the book is now owned. The entry stays in place, marked as now in your
  books, until you leave the page. A wrong press is corrected on the book page.
- **Remove**. It asks first only when something recorded would be lost, and names it.

"Got it" only ever means owning. Borrowing a wished book is a separate flow that starts on the book
page, with who it is from.

A Wishlist book can also be started and finished here, as on [My library](library.md), with its
menu ("Log progress", "Stop") while it is being read.

## States

- **Empty Wishlist:** one warm line and "Add a book".
- **Nothing matches:** says so and offers to clear the search.

## In the address

The search text and the sort.

## Endpoints

- Search and sorts run in the browser, over `GET /me/library/items`.
- Before removing, `GET /me/library/items/{id}/quotes` and `GET /me/library/items/{id}/loans`: the
  item itself shows its rating, notes, Tags and Reading status, but not its Quotes or past Loans.
