# Loans (`/library/loans`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

See which books you lent and which you have from someone, so none is forgotten, and mark one
returned.

## How people reach it

The tabs of [My library](library.md).

## Data, ranked

1. **Lent:** your books that are out.
2. **Borrowed:** the books you have from someone, whether you or the lender recorded the Loan.
3. **History:** returned loans in both directions, in one list, latest return first, all shown.

For each loan: cover, title, Authors, the person, and "since" its start date (in the history, when it
was returned).

Lent and Borrowed are flat lists, longest out first, with loans of unknown start date last and no
"since". Nothing is grouped by person. There is no count of days, no "overdue" and no reminder.

A borrowed book with no loan recorded is not here; [My library](library.md) filters on "borrowed".

## Actions

- **Open** the book.
- **Returned** (lent) or **I gave it back** (borrowed), in one press, dated today. The row stays where
  it is until you leave the page or change the search.
- **Lend a book:** a dialog in which you pick one of your owned books that isn't lent, then who to
  and a date, today unless you change or clear it. Who to is chosen as in "Choosing a member"
  ([shared](shared.md)).
- **Add to my books:** on a loan a member recorded to you, while you don't have the book as borrowed.
  A Wishlist copy turns borrowed. When you own the book, it is not offered.

Borrowing something new starts from [adding a book](add-book.md) or [the book](book.md).

Correcting a date, reopening and deleting happen on [the book](book.md), for any loan you are part
of, whoever recorded it.

## Search

One search over book title and person's name, ignoring case and accents. It narrows all three groups.
No filters and no sort choices.

## States

- **Nothing lent:** one warm line and "Lend a book" (principle 4). With no book to lend, the dialog
  says so.
- **Nothing borrowed:** one warm line and "Add a book".
- **No returned loan:** no history.
- **Nothing matches:** says so and offers to clear the search.
- **Already returned by the other person:** says so where the press was, and shows it as returned.

## In the address

The search text.

## Endpoints

Only what the name of a call does not say.

- `GET /me/loans` holds the loans on your books: `lent` for Lent, `received` for Borrowed.
- `GET /me/loans/borrowed` holds those where a member lent to you, also shown under Borrowed.
- `GET /me/library/items` gives the books "Lend a book" offers, and whether you already have one.
