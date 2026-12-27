# Admin: Authors (`/admin/catalogue/authors`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Find an Author to rename, merge or delete.

## How people reach it

The Catalogue place in Admin mode.

## Data, ranked

1. **Search** by name.
2. The names that match, at most 20, those starting with what is typed first. When 20 show, a line
   asks for more letters.

There is no list of every Author and no detection of duplicates.

## Actions

**Open** an [Author](admin-author.md).

## States

- **Nothing typed yet:** the search field.
- **Nothing found:** says so.

## In the address

The search text.

## Endpoints

`GET /authors?q=`.
