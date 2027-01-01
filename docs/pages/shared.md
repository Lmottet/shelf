# Behaviour shared by every page

The rules every screen follows, which no single piece of code states. They describe behaviour, not
layout or styling; what one screen does is in its code and tests. Principle numbers are the
"UX Principles" in [`PRODUCT.md`](../../PRODUCT.md).

## Choosing a member

Wherever you say who lent you a book or who you lend to, you pick someone in your Circle by default;
an option for anyone else lets you type a name instead.

A book you borrow always has its Loan: who lent it is asked before the book goes into your Library, or
before one you own is said to be borrowed, and closing the question borrows nothing. It is not asked
where a member has recorded lending it to you. A borrowed book with no Loan (added before this rule,
or whose Loan was refused) keeps offering "Who lent it?".

## Audiobooks

An audiobook is not handed over: it is not offered to be lent or borrowed. One already on loan can
still be given back. A book you finished as an audiobook says "Listened to in audio" on your other
Editions of it; their own status is unchanged.

## "Yours" marks

A list of books that is not your own Library marks each book you have: "you have it" (owned or
borrowed) or "on your Wishlist", and finished, being read or abandoned. A wished book reads "You · Wishlist · " followed by where you are with it.
Other books show nothing. The Circle page shows the marks only, with no Start or Finish.

## Authors and Series typed by hand

A typed Author or Series name that matches one already there, ignoring case, accents and repeated
spaces, is that one.

## Quiet lines

A quiet line (principle 3) is for something dated today or yesterday, shown once beside what it is
about. This browser remembers which it has shown, on any page, so another device shows them once
more. A reached Reading goal's Badge adds no second line.

## Page, dialog, or in place

- Anything worth linking to or coming back to is a **page**.
- A **dialog** is only for a short task: a few fields (lending a book) or a confirmation.
- A single value (a rating, a Tag, a Format) changes **in place**.
- There are no drawers.
- Long input is a page: adding a book by hand, writing a Blog Post.

## Beside a list

On desktop, from about 1024 px wide, opening a book or a Meeting from a list keeps that list
(the books of a Series, an Author or a Meeting included) beside it, and "Back to the list", over that list, goes back to it at full width.

- The side list holds what the list showed, its search and filters applied, and scrolls to what is
  open. "Back to the list" returns to where you were in the list.
- It is not part of the address: a reload or a direct link shows the page alone.
- On Loans and Quotes it shows the same entries in a compact form, and choosing one opens its book.
- On the Circle page, choosing a book opens it beside the list. Choosing a person goes to their Library
  as a full page. An owner in a search result opens the book with their copy.
- Narrower than that, the detail is a full page with "Back".

## The way back

A page about one thing (a book, a Series, an Author, a Meeting, a member’s Library, adding a book)
has one link up to its parent, however it was opened: a book to My library, or to The group when it
shows a member’s copy. Opened from a list, "Back to the list" takes its place.

## Saving

- A **single choice** saves at once: a switch, a rating, a Tag, an Answer, the language.
- **Anything typed** (text, a date, a number, a whole form) saves with a button. There is no
  autosave.
- Leaving a page with unsaved changes asks first.

A book of yours in a list that is not a Library (a Series, an Author, a Meeting) also offers Start
or Finish beside its mark, in one press, dated today.

## Confirming

Finishing and abandoning a Reading can be taken back on the spot. Nothing else has an undo. A confirmation is asked only when something typed or recorded would be lost for
good, and it names what goes.

- Asks: removing a book (its rating, notes, Readings, progress, Quotes, Tags and Loans go with it), a Reading, a
  Quote, clearing the scanned books.
- Doesn't ask: detaching a Tag, changing an Answer, removing a Wishlist entry with nothing
  recorded on it.

## Errors and failed saves

Errors appear where the action was. There are no toasts.

- A field's error sits under the field.
- Any other failed save shows its message by the button and keeps what was typed.
- A choice that saves at once flips back and says why.
- A part of a page that fails to load offers "Try again", and the rest of the page keeps working.
- A failed refresh leaves what was already shown on screen.

## Not found

A deleted thing and a wrong address show the same "we can't find this" page, with a link to
Home. A non-Admin opening `/admin/...` sees it too. Beside a list, it fills only the detail side.
Only a wrong address has Proxy large over it.

## Proxy

Proxy, the mascot, is decoration on the web: on every signed-in page, always in view where the
screen is wide enough to hold him beside the page and otherwise at its end, and large on sign-in
and on a wrong address. Never two at once. He never reacts to what the app does, says nothing, and
never stands over text or a control. The other pages outside the app's frame don't have him.

## Loading

A plain loading indicator, with no message about the server waking up: in production an uptime
ping keeps the API awake (`infra/SETUP.md`, "Domain and uptime"). Data already seen stays on screen
while it refreshes.

## Can't reach Hexbound

Only a real sign-out leads to sign-in. When finding out who is signed in fails for any other
reason (an outage, a failing deploy, no network), a "can't reach Hexbound" screen offers "Try again".

While that screen is up, the app asks `GET /healthz` again at intervals, and when it answers,
retries by itself. `/healthz` doesn't look at the database, so it only says the API is there: if
the retry still fails, the screen stays. No health check runs while pages are working.

## Filtering and sorting

- Search text, filters and sort are in the address.
- Each list also remembers its last sort order in this browser. A sort in the address wins.
  A remembered order applies without being written to the address.
- Opening a list from the navigation starts with no search or filter, in the remembered order.
- Lists filter as you type. Lists are never paged, except the blog's, through its "Older posts" link.
