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
   2. your rating;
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

## Actions

### A book you don't have

**Owned**, **Wishlist** and **borrowed**, one press each, with what follows a borrowed press as on
[adding a book](add-book.md) ("from whom", or the Loan a member already recorded).

### Readings and progress

Allowed on any book in your Library, the Wishlist included.

- **Start**, or **read again**, in one press, dated today. Hidden while a Reading is open. When the
  Length is unknown, the same skippable question as in [My library](library.md).
- **Finish** in one press, dated today, then offer the rating. **Stop** in one press, dated today,
  said neutrally (principle 3).
- **Log progress** in place, as on [Home](home.md). After the last page or chapter, or no time left,
  the book asks "Finished?".
- **Add a past reading:** an optional start date, an optional end date, finished or stopped. The end
  date is empty, not today, until it is typed; left empty, the date is unknown.
- **Correct** any Reading's dates, or remove it. **Resume** a stopped one, which clears its end date
  and its "stopped".
- A Reading's **progress history** shows when you open it: entries can be corrected or removed, and
  while the Reading is open one can be added for a past day.
- **A missing Length** skipped at the start is offered quietly beside progress logging on an open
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

- **Owned:** "Lend" (who to and a date), then "Returned". You pick a member by default; an option
  for someone outside the group lets you type a name instead.
- **Borrowed:** "I gave it back" when there is an open Loan, and "I own it now". With no Loan
  recorded, "Who from?" is offered, never insisted on: a member who owns it and has not lent it out,
  or, for someone outside the group, a typed name.
- **Wishlist:** "Got it", and "I borrowed it", which asks from whom as on
  [adding a book](add-book.md).
- **A wrong "Got it":** owned changes back to Wishlist or borrowed, in place.
- **While a Loan is open,** ownership can't change: the page says why and offers to mark it returned.
- **Any Loan you are part of,** whoever recorded it, can have its dates corrected or be reopened, or
  be deleted if recorded by mistake, which asks first. Between two members, only the lender changes who it was lent to.

### The book itself

- **Series:** any member adds, changes or removes this book's Series and position, for everyone,
  and can create a Series. Removing doesn't ask. Renaming is on the Series page.
- **Nothing else is editable**, including by whoever added a book by hand: an Admin corrects it, from
  Admin mode. There is no "report a mistake".

### Removing

"Remove from my books" sits at the end of your copy. The confirmation names only what you actually
have: Readings and progress, rating, notes, Tags, Quotes, Loans, and says if a Loan is still open.
Afterwards you stay on the page, which offers the three ways to add it.

## Someone else's copy

Choosing a person under "Who has it", or arriving with `?with=`, shows their copy, read-only, one
person at a time: status and progress, rating, Tags, Quotes, notes, Readings and Loans. Empty
sections are hidden (principle 4).

Their spoiler Quotes (passage and comment) and spoiler Tags stay blurred until you press them, for
that visit only. Your own are never blurred.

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

- `GET /editions/{id}`: the book. `GET /editions/{id}/holders`: who has it, and your item's id.
- `GET /me/library/items`: your copy (status, rating, notes, Tags, progress).
- `GET`, `POST /me/library/items/{id}/readings`, `PATCH` and `DELETE .../readings/{reading_id}`,
  and `GET`, `POST`, `PATCH`, `DELETE .../readings/{reading_id}/progress`.
- `GET`, `POST`, `PATCH`, `DELETE /me/library/items/{id}/quotes`.
- `POST /me/library/items` to add, `PATCH` (rating, notes, ownership) and
  `DELETE /me/library/items/{id}`.
- `GET /tags`, `PUT` and `DELETE /me/library/items/{id}/tags/{tag_id}`, `POST /tag-suggestions`,
  `GET /me/tag-suggestions`.
- `GET`, `POST /me/library/items/{id}/loans`, `PATCH` and `DELETE /me/loans/{id}`,
  `POST /me/loans/{id}/return`.
- `GET /me/loans/borrowed` for a Loan where a member lent to you, and
  `POST /me/loans/{id}/borrowed-item`.
- `GET /users/names` for the members you can lend to.
- `POST /editions/{id}/length`.
- `GET /series`, `POST /series`, `PUT` and `DELETE /editions/{id}/series/{series_id}`.
- Someone else's copy: `GET /libraries/{id}` (the name and the books), and its
  `.../items/{item_id}/readings`, `.../readings/{reading_id}/progress`, `.../quotes` and
  `.../loans`.

## API needed first

- [Loans between members](https://github.com/Lmottet/shelf/issues/388), to pick a member as the lender, and
  to delete or correct a Loan a member recorded to you.

There is no read of a single Library Item of your own. The list of your books does the job.
