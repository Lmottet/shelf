# Admin: Tags (`/admin/catalogue/tags`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Keep the list of Tags that everyone picks from.

## How people reach it

The Catalogue place in Admin mode.

## Data, ranked

1. **The Tags**, by name: name, colour and a mark on spoiler Tags.
2. **Moods**, in their own group, shown the same way.

Which books carry a Tag is not shown.

## Actions

- **Add** a Tag, in a dialog: name, colour, spoiler and Mood.
- **Edit** a Tag, in the same dialog.
- **Delete** a Tag. It always asks first, and says whether books have it: if they do, it will be
  removed from them; if not, that no book has it. Both ask, because a Tag deleted by mistake has to
  be typed in again.

## States

- **No Tag yet:** offers to add the first one.
- **A name already taken** (ignoring case): says so under the field.

## In the address

Nothing.

## Endpoints

`GET /tags`, `POST /tags`, `PATCH /tags/{id}`, `DELETE /tags/{id}`, and whether a Tag is used
([to build](https://github.com/Lmottet/shelf/issues/411)).

## API needed first

[Say whether a Tag is on any book](https://github.com/Lmottet/shelf/issues/411).
