# Admin: a Blog Post (`/admin/blog/{id}`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Write a Post comfortably, check how it will read, and publish it.

## How people reach it

From [Admin Blog](admin-blog.md): "New Post", or choosing one. Either Admin can work on any
Post. Desktop-first: writing is not designed for phones.

## Data, ranked

1. **The text,** plain Markdown, with its **title**.
2. **The preview,** looking like the [public page](blog-post.md) and showing what is typed,
   unsaved changes included.
3. **Whether it is a draft or published,** with its publication date.
4. **What goes with it:** Poster and its description (alt text), excerpt (empty means the start
   of the text), language, the author's own rating from 1 to 5, the books, Series and Authors it
   points to, and its address (slug), editable until the first publish.

## Writing

- **Buttons:** bold, italic, heading, link, bulleted and numbered list, quote, image.
- **Shortcuts:** Ctrl+B, Ctrl+I, Ctrl+K for a link.
- **While typing:** Enter continues a list, and pasting a web address over selected text makes it
  a link.
- **A short Markdown memo,** one press away. Tables and the rest are typed by hand.
- **The preview** sits beside the text on a wide screen and updates while you type. It can be
  hidden to write on the full width. On a narrow screen you switch between the two.

## Images

- **In the text:** drop, paste or choose a file, and it goes where the cursor is. A description
  is asked for, and can be left empty.
- **Poster:** upload one or pick one of the Post's images. Its description is required. It can be
  removed.
- PNG, JPEG or WebP, up to 5 MiB. There is no image manager: images no longer used are removed
  automatically.

## Actions

- **Save** with one button: text, Poster, excerpt, rating, language, address and the books,
  Series and Authors. On a published Post it changes what readers see, and a line by the button
  says so. There is no separate draft of a published Post.
- **Point to** books, Series and Authors, up to 30, searched by title, Author or ISBN for a book
  and by name for the others, in the order the Admin puts them.
- **Publish,** in one press, saving unsaved changes first. A line by the button says that the
  first publish fixes the address and the date for good.
- **Unpublish,** in one press. It goes back to a draft and keeps its address and date.
- **Delete.** The confirmation names the Post and says it goes for good, with its images.

## Unsaved text

There is still no autosave to Shelf: nothing is sent or published until "Save". This page also
keeps unsaved text in this browser, so that a crash or a lost Session doesn't lose an evening's
writing. Coming back offers it again, to restore or discard.

## States

- **A refused save or publish** says why by the field or the button, and keeps what was typed: an
  empty text (to publish, or on a published Post), an author with no name yet, an address already
  taken, a Poster without a description.
- **Part of a save fails** (the books, Series and Authors are sent apart from the rest): says
  which part, and keeps it unsaved.
- **An image that can't be uploaded** (too large, wrong type, image storage unavailable) says so
  where it was added. Writing and saving go on.
- **Both Admins on one Post:** the last save wins.
- **No such Post:** the shared "not found" page.

## In the address

Nothing but the Post.

## Endpoints

- `GET /admin/blog/posts/{id}`, `PATCH` and `DELETE` of the same.
- `PUT /admin/blog/posts/{id}/references`.
- `POST /admin/blog/posts/{id}/publish` and `/unpublish`.
- `POST /admin/blog/posts/{id}/images` and `/images/{image_id}/confirm`.
- `GET /series` and `GET /authors` for suggestions.
- [Admin search over all shared Editions](https://github.com/Lmottet/shelf/issues/316), which does
  not exist yet.

## API gaps

- The book search waits for [#316](https://github.com/Lmottet/shelf/issues/316), and the page is
  built once, in its final form, so it waits too.
