# Adding a book (`/library/add`, `/library/add/manual`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Put a book in your Library from its ISBN, with as little typing as possible (principle 8), or type
it in when no provider knows it. Several books can follow one another.

## How people reach it

"Add" on [My library](library.md) and [Wishlist](wishlist.md), and the empty states of [My library](library.md) and
[Wishlist](wishlist.md). Adding by hand is reached from a link that is always on `/library/add` ("No ISBN? Search by
title"), and from a lookup that finds nothing ("Add it by hand").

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
- **Borrowed, from whom?** After the press, and optional: who lent it, and the date, today unless
  you change or clear it. Members are offered among those who own the book and have not lent it out ("Choosing a member",
  [shared](shared.md)), and the Loan shows on their side at once.
- **A member already recorded that they lent it to you:** the borrowed press links to that Loan and
  asks nothing.
- **Added list:** each entry links to its book, where a mistake is corrected. A trip to adding by
  hand keeps the list; leaving for anywhere else clears it.

## Scanning with the camera

For phones and tablets, iPhone and iPad included, through a scan button beside the ISBN field. Typing is
unchanged. There is one scanner for one book or a pile, and for only checking who has a book: close
the list without adding and nothing changes.

### Each scan

The camera pauses on the book and shows it. For a book Hexbound has, it also says:

- whether it is yours: owned, borrowed, on your Wishlist, or "You don’t have it";
- which other members own this Edition, and whose copy is lent out. Those who borrowed it or want
  it are not listed;
- if no other member owns this Edition, that one owns another of the same tome ("Marc has another
  edition").

If this can’t be read, the card says so, with "Try again", as it does for a book that couldn’t be
looked up or checked. Then:

- **Scan more** keeps the book in the list and restarts the camera.
- **Done** keeps it and closes the camera on the list.

Neither adds anything yet, so one scanned book takes two presses, Done and then the list's add: an
exception to principle 8's one press.

A slow lookup blocks neither: the book's details appear in the list when they arrive. A barcode that
was read flashes, and vibrates where the phone can; there is no sound. A book already in the list is
highlighted, not listed twice. A barcode that is not an ISBN is ignored.

### The list

One choice for all of it, **owned** unless changed (or `?as=`), which each book can override as soon as it is
in the list (one not found is chosen on the form by hand). One
press adds every book that is ready; scanning alone never adds. Each book says beforehand what the
press will do:

- not in your Library: added;
- on your Wishlist or borrowed, chosen as owned: becomes owned;
- on your Wishlist, chosen as borrowed: becomes borrowed;
- already what you chose, or a choice that would take something away (owned to Wishlist or
  borrowed, borrowed to Wishlist): skipped.

The choices are saved with the list. The list’s choice is, in order: what was picked on the list;
else the `?as=` of the page; else the `?as=` of the page its first book was scanned on, so that leaving
and returning keeps it; else owned. The form by hand fills the book’s choice, its own or
the list’s, and adding it returns to the page as it was opened. A book set back to the list's choice follows the list again.

A borrowed book takes the Loan a member already recorded, if there is one. Otherwise "from whom" is
asked after adding, as above.

Books the press added leave the list and join the added list. Those it skipped leave the list too.
Those that failed stay, with a retry. With no
signal, a press waits, says so under the list, and finishes when the signal returns.

A book that needs you stays in the list and holds back no other:

- **Only Google Books knows it:** you confirm it, one book at a time, with a press on its own entry,
  which adds it as chosen. "Not this book" leads to adding by hand.
- **Not found:** add it by hand, its ISBN filled in and its choice the filled one.
- **Couldn't check:** try again. A scan with no signal waits and is looked up when the signal
  returns, while the page stays open.
- **Too many lookups:** the others wait their turn by themselves.

Each book can be taken off the list on its own. A book added by hand leaves the list too. The list is saved on the phone until you add its books or
clear it, which asks first, so a reload or a closed tab loses nothing. It is saved per account, and signing out does
not clear it.

## Adding by hand

One form, saved by the same three choices as above: one press creates the book, adds it and returns
to the ISBN field of `/library/add`, where the book joins the added list, with "from whom" offered
if it was borrowed.

1. Title (required), with [the books Hexbound already has](#books-hexbound-already-has) under it,
   as its hint says.
2. Authors, suggested as you type so that the same one isn't created twice. A new name can be added.
3. Format, physical unless changed.
4. ISBN, if you know it. It comes filled in when a lookup led here.
5. Optional: Length (pages, chapters or duration, following the Format), year, language, and the
   address of a cover image.

Series is not on this form: it is set on the book page.

### Books Hexbound already has

So that a book without an ISBN is not typed in twice. There is no separate search step: as you
type the title, the first few matching books appear under the field, each with cover, title,
Authors, year, language and Format, enough to tell two Editions apart.

- **Picking one** replaces the form with that book and the same choices as after an ISBN lookup,
  "You already have it" included. After adding, you are back on `/library/add`, where it joins the
  added list.
- **Picking none** blocks nothing: you go on typing and save your own, with no "are you sure?".

They also appear when a lookup led here with an ISBN, since the book may have been typed in
without one. Picking one does not give it that ISBN: only an Admin corrects a book.

Coming from an empty Wishlist or an empty Borrowed list, that choice is the filled one (`?as=`),
and Enter in the form by hand takes it.

## States

- **Nothing typed yet:** the field, and the link to adding by hand.
- **Not a valid ISBN:** says so under the field.
- **Camera refused or unavailable:** the scanner says so in place and how to allow it. Typing still
  works.
- **Scanner starting:** the viewfinder shows loading until the camera's picture does.
- **Scanning couldn't load** (the connection failed while fetching the scanner or what reads barcodes):
  says so, not that the camera is missing, with "Try again": in the scanner, or under the ISBN field if
  the scanner itself didn't arrive. Typing still works.
- **Looking up:** can take a while (up to about 8 seconds). The ISBN stays in the field.
- **Not found:** "Add it by hand", then "Try again", which asks the providers afresh.
- **Couldn't check just now** (a provider is down or slow): only "Try again". It does not offer the
  form: a book typed with its ISBN is what everyone then gets for that ISBN, in place of what a
  provider would have said.
- **Too many lookups:** says how long to wait, and keeps the ISBN.
- **The book was created but adding it failed:** trying again only adds it, without creating it
  twice.
- **By hand, with an ISBN Hexbound already has:** says so and offers that book.

## In the address

The ISBN looked up, so that "Back" returns to the same book. The by-hand form carries the ISBN it
was opened with, and nothing else typed.

## Endpoints

- A book on your Wishlist also answers 409 to an add, so the page reads your own items first.
  "Got it" and "I own it now" are changes of ownership. An add refused that way all the same (the
  book got there first) reads them again and does what was chosen, taking nothing away.
- The borrowed press reads the Loans naming you as borrower, and takes an open one with no item
  yet instead of adding.
- A create refused for its ISBN names no book: a search by that ISBN finds it.
- "Too many lookups" says how long from `Retry-After`.
