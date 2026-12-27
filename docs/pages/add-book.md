# Adding a book (`/library/add`, `/library/add/manual`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Put a book in your Library from its ISBN, with as little typing as possible (principle 8), or type
it in when no provider knows it. Several books can follow one another.

## How people reach it

"Add" in the navigation, and the empty states of [My library](library.md) and
[Wishlist](wishlist.md). Adding by hand is reached from a link that is always on `/library/add`, and
from a lookup that finds nothing.

## Adding by ISBN

The lookup starts by itself as soon as the ISBN typed or pasted is complete and valid, and Enter
starts it too. Ten characters starting with 978 or 979 wait for the rest or for Enter, since they
may be the start of an ISBN-13.

Adding the book never happens by itself: looking up only shows it.

### Data, ranked

1. The ISBN field.
2. The book found: cover, title, Authors.
3. Series and Series position, Format, year and language, to check it is the right one.
4. What you can do with it.
5. The books added since you opened the page, newest first, each with how it was added.

### Actions

- **A book you don't have:** one press adds it as **owned**. **Wishlist** and **borrowed** sit at
  the same step, one press each. Nothing else is asked. The field is then empty and ready for the
  next one.
- **A book only Google Books knows** looks the same, and the press confirms it and adds it. "Not
  this book" leads to adding by hand.
- **A book you already have** says so before you press anything:
  - owned: "You already have it", with a link to the book;
  - Wishlist: "Got it", as on the Wishlist, and a link to the book, where borrowing it starts;
  - borrowed: "You borrowed it", with "I own it now" and a link to the book.
- **Borrowed, from whom?** After the press, and optional: the name of who lent it, and the date,
  today unless you change or clear it. With
  [borrower-started Loans](https://github.com/Lmottet/shelf/issues/388), it also offers the members
  who own the book and have not lent it out, and picking one shows the Loan on their side.
- **A member already recorded that they lent it to you:** the borrowed press links to that Loan and
  asks nothing.
- **Added list:** each entry links to its book, where a mistake is corrected. A trip to adding by
  hand keeps the list; leaving for anywhere else clears it.

## Adding by hand

One form, saved by the same three choices as above: one press creates the book, adds it and returns
to the ISBN field of `/library/add`, where the book joins the added list, with "from whom" offered
if it was borrowed.

1. Title (required).
2. Authors, suggested as you type so that the same one isn't created twice. A new name can be added.
3. Format, physical unless changed.
4. ISBN, if you know it. It comes filled in when a lookup led here.
5. Optional: Length (pages, chapters or duration, following the Format), year, language, and the
   address of a cover image.

Series is not on this form: it is set on the book page.

## States

- **Nothing typed yet:** the field, and the link to adding by hand.
- **Not a valid ISBN:** says so under the field.
- **Looking up:** can take a while (up to about 8 seconds). The ISBN stays in the field.
- **Not found:** "Add it by hand", then "Try again", which asks the providers afresh.
- **Couldn't check just now** (a provider is down or slow): only "Try again". It does not offer the
  form: a book typed with its ISBN is what everyone then gets for that ISBN, in place of what a
  provider would have said.
- **Too many lookups:** says how long to wait, and keeps the ISBN.
- **The book was created but adding it failed:** trying again only adds it, without creating it
  twice.
- **By hand, with an ISBN Shelf already has:** says so and offers that book.

## In the address

The ISBN looked up, so that "Back" returns to the same book. The by-hand form carries the ISBN it
was opened with, and nothing else typed.

## Endpoints

- `GET /me/library/items`: to know whether you already have the book.
- `POST /editions/lookup`, with `bypass_miss_cache` for "Try again" after "not found", and
  `POST /editions/lookup/confirm` for a book only Google Books knows.
- `POST /me/library/items` to add. `PATCH /me/library/items/{id}` (ownership) for "Got it" and "I
  own it now": a book on your Wishlist also answers 409 to an add, so the page checks first.
- `GET /me/loans/borrowed`, then `POST /me/loans/{id}/borrowed-item` when a member already recorded
  the Loan.
- `POST /me/library/items/{id}/loans` for "from whom", with `started_on` unless the date was cleared.
- `GET /editions/{id}/holders` for the members who own it, once they can be picked.
- `GET /authors` for suggestions, `POST /editions` to create the book.

## API gaps

- Picking a member as the lender needs
  [borrower-started Loans](https://github.com/Lmottet/shelf/issues/388). Until then "from whom" takes
  a typed name.
- A book without an ISBN can't be searched by title before typing it in
  ([find an existing Edition by title](https://github.com/Lmottet/shelf/issues/389)), so two people
  can create it twice.
