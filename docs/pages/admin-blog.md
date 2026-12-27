# Admin: Blog (`/admin/blog`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find a Post to work on, or start one.

## How people reach it

The Blog place in Admin mode.

## Data, ranked

1. **Drafts,** then **published Posts,** each most recently edited first. For each: title,
   language, author and, once published, the publication date and the date of a later edit. A
   draft shows no date: the API gives none for its last edit.

## Actions

- **New Post:** a dialog asks for a title and a language, then the new draft
  [opens](admin-post.md). Its address (slug) is made from the title.
- **Open** a [Post](admin-post.md), as a full page.

## States

- **No Post yet:** says so, with "New Post".
- **A title refused** in the dialog says why under the field.

## In the address

Nothing.

## Endpoints

- `GET /admin/blog/posts`.
- `POST /admin/blog/posts`.
