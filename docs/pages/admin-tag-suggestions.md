# Admin: Tag Suggestions (`/admin/catalogue/suggestions`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Say yes or no to the Tags members ask for.

## How people reach it

The Catalogue place in Admin mode. Nothing notifies an Admin, so the link to this page shows how
many Suggestions are waiting, inside Admin mode only.

## Data, ranked

1. The waiting Suggestions, oldest first: the name, the note, who asked (their email if they haven't
   chosen a name) and when.

Decided Suggestions are not shown.

## Actions

- **Accept:** opens the [Tag](admin-tags.md) dialog with the suggested name filled in, so it can be
  corrected and given a colour and its settings.
- **Reject**, in one press. There is no reason to give.

Nobody is notified either way: the member sees the outcome in the Tag picker of
[a book](book.md).

## States

- **Nothing waiting:** says so.
- **A Tag with this name exists:** says so in the dialog. Change the name, or close it and reject.
- **Already decided** (by the other Admin): says so and refreshes the list.

## In the address

Nothing.

## Endpoints

- `GET /tag-suggestions`, `POST /tag-suggestions/{id}/accept`,
  `POST /tag-suggestions/{id}/reject`.
- `GET /users`, to name who asked.
