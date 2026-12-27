# Blog (`/blog`)

The public list of Blog Posts. It is served as plain HTML, outside the app
([ADR 0013](../adr/0013-public-blog-rendered-by-a-small-worker.md)), so of the rules in
[`shared.md`](shared.md) only those this file names apply. Nothing on it addresses the reader
directly (principle 1).

## Purpose

Find something to read, as someone outside the group or as a member.

## How people reach it

A search engine or a shared link, `/` for a browser with no member marker (once the first Post is
published), the user menu in the app, and the "back to the blog" links of a
[Post](blog-post.md).

## Data, ranked

1. **The published Posts,** newest first publication first, 20 to a page. For each: Poster if it
   has one, title, excerpt, author, publication date, the author's rating out of 5 if it has one,
   and its language.

The header is the blog's own, the same for everyone: the blog's name and a discreet link to sign
in or open the app.

## Actions

- **Open** a [Post](blog-post.md).
- **Show one language,** or all.
- **Older posts:** a plain link to the next 20, keeping the language. No "load more" button, since
  the page runs no JavaScript.
- **Subscribe** to the Atom feed.

## States

- **Nothing published:** one line saying so.
- **Nothing in the chosen language:** says so, with a link to all Posts.
- **Can't load:** a short message with "Try again", which reloads the page. It does not retry by
  itself.
- **A page address that can't be read:** the blog's "we can't find this", with a link to `/blog`.

## In the address

`language` (`fr` or `en`, absent for all) and `cursor` for older pages. The page around the list
is in the chosen language, French when there is none.

## Endpoints

- `GET /blog/posts`.
