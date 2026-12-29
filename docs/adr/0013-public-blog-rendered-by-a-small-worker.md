---
status: accepted
---

# The public blog is plain HTML from a small Worker, not TanStack Start

**Context**: Blog Posts are public, and must be readable by search engines and link previews, so they
need full HTML. The rest of the web app is a signed-in single-page app served as static files with no
server code (ADR 0009). Issues #1 and #31 assumed TanStack Start would render the blog. Workers Free
allows 10 ms of CPU per request.

**Decision**:

- **One Worker in `apps/web`, same deploy.** It answers `/`, `/blog`, `/blog/{slug}`,
  `/blog/feed.xml`, `/blog/sitemap.xml` and `/assets/*` (below). Every other path stays a static file
  that never runs it.
- **React renders to a string, and nothing hydrates.** The Worker reuses the app's components,
  stylesheet and contract client. Reading a Post downloads no application JavaScript.
- **`markdown-it` with raw HTML off** renders Post bodies.
- **`/` only decides.** A browser with the member marker cookie gets the app; any other is redirected
  (302) to `/blog` once the public list holds a Post. While it is empty, or the API does not answer
  within 3 seconds, the app is served. The cookie says "a member uses this browser" and grants
  nothing: the Session cookie belongs to the API's host, so the Worker never receives it. The app
  sets it on "Sign in" and whenever it finds a signed-in User, and removes it on sign-out; the Worker
  writes it again on each visit to `/`.
- **The Worker also serves `/assets/*`**, to have them kept for good and to answer 404 for a file
  that is not there.
- **The Worker answers 404 for a missing `/sitemap.xml` or `/.well-known/*` file**, which would
  otherwise be the app's page: a crawler reads that as a broken file. A file added under
  `public/` at such a path is served as it is.
- **The Worker sets its own headers**: the blog's policy allows no script.
- **Dark mode is CSS**: the shared dark tokens, under `prefers-color-scheme`.
- **The Worker's errors stay in Cloudflare's logs**, an exception to ADR 0015: no Sentry SDK, which
  would cost CPU time and a second allow-list. An uptime monitor on `/blog` says when it is down.
- **Workers Cache is on**, following the `Cache-Control` the public blog endpoints already send.
- **`@cloudflare/vite-plugin` 2 and the `cf` CLI** replace Wrangler: `cloudflare.config.ts` instead of
  `wrangler.jsonc`, and one `pnpm dev` for the app and the blog.

**Why**: Start works, but it replaces the entry files of the whole app, makes its start-up code run on a
server and needs a new CSP approach, all to serve a few read-only pages. The Worker is about 75 lines in
a prototype, and the signed-in app does not change. The Markdown library decides the CPU time, not the
framework.

## Considered Options

- **TanStack Start, blog routes only.** Rejected for the reasons above. It becomes the better choice
  if the blog turns interactive (comments, live search).
- **Prerendering at build time.** Rejected: publishing a Post would have to trigger a build.
- **A Worker that only fills in `<head>`.** Rejected: the Post's text would still need JavaScript.
- **A separate blog app.** Rejected: a second build and deploy, against ADR 0002.
- **`react-markdown`.** Rejected: about 21 ms of CPU for a Post of 8,300 characters, against about
  3.5 ms for `markdown-it`.
- **The blog at `/` and members' Home at `/home`.** Rejected: a cached `/` is served before any cookie
  is read, so it needs a second, uncached layer, and Home and the API's return paths would move. Posts
  have the same address either way.
- **Version 1 of the Vite plugin, with Wrangler.** It works, but a new feature should not start on
  the version being replaced.

## Consequences

- Going between the blog and the app reloads the page.
- Blog pages are the same for every reader: no user menu, and the language comes from the Post or the
  address, never from the browser.
- An edited or unpublished Post can be seen once more, up to a day later, while its page refreshes.
- A deploy empties the cache. While it is on, static files count towards the 100,000 free requests a
  day.
- The API sees the Worker's address, not the reader's, so all blog reads share one rate-limit bucket.
  Nothing
  limits one reader. The Worker's rate limit binding refused none of 400 requests in 37 seconds
  (2026-12-29), and the zone's one WAF rule stays on the images: sharing it with the blog risked
  blocking real readers. Someone flooding the blog can make it say it can't load, not the app.
- `cf` and version 2 of the plugin date from December 2026 and may still move. `cf migrate` refuses
  TanStack Router projects, so `cloudflare.config.ts` is written by hand.
- `deploy.yml` and `infra/SETUP.md` move from Wrangler to `cf` with the change.

## How to evaluate this yourself

- The measurements are on the `research/blog-rendering` branch, `docs/research/blog-rendering.md`.
- The CPU figures come from Cloudflare's local runtime, not from Cloudflare. After the first deploy,
  read the Worker's CPU time in the dashboard for a long Post that is not cached.
- `cf deploy` has only been tried as a dry run. Check that the existing API token is enough, and that
  `hexbound.page` stays attached to the Worker.
- Open a Post with JavaScript off: the text, title and Poster should all be there.
