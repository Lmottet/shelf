# Blog Post (`/blog/{slug}`)

Served like the [list](blog.md): plain HTML, outside the app, with its header, and addressing
nobody directly (principle 1). The whole page is in the Post's language.

## Purpose

Read one Post.

## How people reach it

The [list](blog.md), a shared link, a search engine or the feed.

## Data, ranked

1. **Poster** if it has one, **title** and **text**.
2. **Author,** publication date, the date of its last update if it was edited after publication,
   and the author's rating out of 5 if it has one, shown as their verdict.
3. **The books, Series and Authors** it points to, after the text, in the Admin's order: a book's
   cover, title, Authors, Series and year, and "Source: BnF" with the day when its data is from
   there; a Series' or an Author's name.

The cards are not links: readers aren't signed in, and every page they would lead to asks them
to. Nothing on them comes from a Library. A missing cover is normal (principle 4).

## Actions

- **Go to the list** of Posts.
- Follow the links written in the text.

## States

- **No such Post,** or one that is a draft or was unpublished: the blog's "we can't find this",
  with a link to `/blog`, not Home.
- **Can't load:** a short message with "Try again", which reloads the page.
- A change or an unpublishing can take a few minutes to show, and an old copy can be seen once
  more for up to a day.

## In the address

The slug.

## Endpoints

- `GET /blog/posts/{slug}`.
