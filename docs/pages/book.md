# The book (`/books/{editionId}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Look after your copy of a book (where you are with it, what you think of it, who has it on loan), see
what the book is, and find who in the group has it and what they made of it.

One page per book, whether or not it is in your Library.

## How people reach it

Choosing a book anywhere: [Home](home.md), [My library](library.md), [Wishlist](wishlist.md),
[adding a book](add-book.md), [Loans](loans.md), [Quotes](quotes.md), [The group](group.md), [a member's Library](member-library.md), [a Series](series.md),
[an Author](author.md), a Meeting. From a list, on desktop, it opens beside the list.

## Data, ranked

1. **The book:** cover, title, Authors. A missing cover is a plain placeholder, never flagged.
2. **Your copy**, when the book is in your Library, whether owned, borrowed or on the Wishlist:
   1. where you are with it (being read, with progress as on Home; finished; stopped) and the next
      thing to do;
   2. your rating, once you have started the book;
   3. "lent to" or "borrowed from", with the name;
   4. your Tags, Moods shown apart;
   5. your Quotes;
   6. your notes;
   7. your Readings, past and current, and your past Loans.
3. **About the book:** Series and Series position, then Format and Length, year, language and ISBN.
   Authors and Series are links. A book added by hand says so in one quiet line, without saying who
   added it. A book with data from the BnF (its `bnf_retrieved_on` is set, whatever its source)
   credits it in one quiet line, "Source : BnF" with that date, in French and English, which its
   licence requires (ADR 0016).
4. **Who has it:** the members who own it, with "lent" where it applies, and, apart from them, those
   who borrowed it (they may have given it back) or have it on their Wishlist. Then the same for the
   same tome in other editions.

Nothing flags missing data (principle 4). Missing notes, Tags or Quotes on your own copy are offers
to add them.

## Layout

Behaviour only; the look is in DESIGN.md.

- The title, Authors, Series and facts stand together. Where there is room, the cover and "Who has
  it" are a column beside them and your copy; on a phone "Who has it" comes last.
- The page leads with one thing to do: log progress and finish, start, or read again.
- **Actions** holds what is not the point of the page, in two groups: **your copy** (lend, resume a
  finished Reading, clear the rating, move to Wishlist, mark as borrowed) and **this book, for the
  whole group** (its Series). "Remove from my books" is last.
- A part with nothing in it (Tags, Quotes, notes, past Readings) is only its button to add one;
  those buttons share a row.

## Actions

### A book you don't have

**Owned**, **Wishlist** and **borrowed**, one press each, with what follows a borrowed press as on
[adding a book](add-book.md) ("from whom", or the Loan a member already recorded).

### Readings and progress

Allowed on any book in your Library, the Wishlist included.

- **Start**, or **read again**, in one press, dated today. Hidden while a Reading is open.
- **Finish** in one press, dated today, then offer the rating. **Stop**, behind the button on the
  Reading being read, dated today, said neutrally (principle 3).
  **Undo** a Finish right after. **Resume** a stopped Reading from the page, a finished one from
  Actions.
- **Start timer**, **Pause**, **Resume** and **Stop timer** as on [Home](home.md), on the Reading
  being read.
- **Finish** logs the last page or chapter, or no time left, when the Length is known. That entry
  follows a corrected finish date, and Undo takes it back.
- **Finish** or **Stop** on a Reading with a timer also stops the timer; the reading time stays. A
  timer running over 24 hours must be stopped first.
- A Reading's **reading times** show when you open them: each with its day, start, end and how
  long. They can be added for the past (on any Reading), corrected or removed. None changes your
  progress.
- **Log progress** in place, as on [Home](home.md). After the last page or chapter, or no time left,
  the book asks "Finished?".
- **Add a past reading:** an optional start date, an optional end date, finished or stopped. The end
  date is empty, not today, until it is typed; left empty, the date is unknown.
- **Correct** any Reading's dates, or remove it, from the button on that Reading.
- The Reading being read is shown once, with where you are and since when; the list below holds the
  others.
- A Reading's **progress history** shows when you open it: entries can be corrected or removed, and
  while the Reading is open one can be added for a past day.
- **A missing Length** is offered quietly beside progress logging on an open
  Reading ("Add the page count", or the chapter count or duration), and nowhere else.

### Rating, Tags, Quotes, notes

- **Rating** (1 to 5) changes in place and can be cleared.
- **Tags** attach and detach in place. When nothing matches what you type, the picker offers
  "Suggest a tag": a name and an optional note. Your pending and rejected suggestions show at the
  bottom of the picker, which is the only place you learn the outcome.
- **Quotes** and **notes** are written in place, in their own section, with a Save button. A Quote is
  a passage, an optional page or chapter, an optional comment and a spoiler switch. Quotes can be
  corrected and removed.

### Ownership and Loans

- **Owned:** "Lend" (who to and a date), then "Returned". Who to is chosen as in "Choosing a member"
  ([shared](shared.md)).
- **Borrowed:** "I gave it back" when there is an open Loan, and "I own it now". With no Loan
  recorded, "Who from?" is offered, never insisted on: a member who owns it and has not lent it out,
  or, for someone outside the group, a typed name.
- A book you own and have at home says nothing about ownership: "Lend" is in Actions.
- **Wishlist:** "Got it", and "I borrowed it", which asks from whom as on
  [adding a book](add-book.md).
- **A wrong "Got it":** owned changes back to Wishlist or borrowed, in place.
- **While a Loan is open,** ownership can't change: the page says why and offers to mark it returned.
- **Any Loan you are part of,** whoever recorded it, can have its dates corrected or be reopened, or
  be deleted if recorded by mistake, which asks first. Between two members, only the lender changes who it was lent to.

### The book itself

- **Series:** any member, from Actions, adds, changes or removes this book's Series and position, for everyone,
  and can create a Series. Removing is in the form that edits the position, and asks first, saying it is for everyone. Renaming is on the Series page.
- **Nothing else is editable**, including by whoever added a book by hand: an Admin corrects it, from
  Admin mode. There is no "report a mistake".

### Removing

"Remove from my books" ends the Actions menu. The confirmation names only what you actually
have: Readings and progress, rating, notes, Tags, Quotes, Loans, and says if a Loan is still open.
Afterwards you stay on the page, which offers the three ways to add it.

## Someone else's copy

Choosing a person under "Who has it", or arriving with `?with=`, shows their copy, read-only, one
person at a time: status and progress, rating, Tags, Quotes, notes, Readings (with their progress
and ended reading times; a running timer is not shown) and Loans. Empty
sections are hidden (principle 4).

Their spoiler Quotes (passage and comment) and spoiler Tags stay blurred until you press them, for
that visit only. Your own are never blurred.

When you have the book too, your Reading status and Start or Finish stand above their copy.

`?with=` works for anyone whose Library has the book, whether owned, borrowed or on the Wishlist. If
their Library doesn't have it, it is ignored.

## States

- **No such book:** the shared "not found" page.
- **No other member owns it, borrowed it or has it on their Wishlist,** in this edition or another of
  the same tome: "Who has it" is not shown.
- **Your copy, the book and "Who has it"** load and fail on their own.
- **A refused save** (progress past the Length, a Loan that is no longer open) says why where the
  action was.

## In the address

`?with={libraryId}`, the person whose copy is open.

## Endpoints

Only what the name of a call does not say.

- `GET /editions/{id}/holders` also gives your item's id.
- There is no read of a single Library Item of your own: the list of your books does the job.
- `GET /me/library/items/{id}/loans` holds only the Loans you recorded. One a member recorded, lending
  to you, comes from `GET /me/loans/borrowed`.
- Resuming a stopped Reading is a `PATCH` with `finished_on: null`. With an `outcome` sent too, a
  cleared date is an unknown one.
- `POST /editions/{id}/length` fills only a Length that is unknown.
- A new Series is created first, then the book is put in it.
