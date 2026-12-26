# Rendering the public blog with TanStack Start on Cloudflare

Research for [TanStack Start for the public blog on Cloudflare](https://github.com/Lmottet/shelf/issues/305), 2026-12-26.
Versions tested: `@tanstack/react-start` 1.170.3, `@tanstack/react-router` 1.172.1, Vite 8.4.6, React 19.3.1, `@cloudflare/vite-plugin` 1.72.4, Wrangler 4.177.0.

"Measured" means a throwaway app run in Cloudflare's local runtime (`wrangler dev`), never on Cloudflare itself.

## Answer

**Yes, with one risk to check on Cloudflare before committing: CPU time.** The blog can be server-rendered while every signed-in page stays a static file, at $0.

## Findings

### Server rendering per route works

- A route sets `ssr` to `true`, `false` or `'data-only'`, and `defaultSsr` changes the default. A child can only be stricter than its parent, so a parent set to `false` cannot hold a rendered blog route ([Selective SSR](https://tanstack.com/start/latest/docs/framework/react/guide/selective-ssr)).
- Measured: a blog route came back as full HTML with its `<title>` and `og:title`. A route with `ssr: false` sent only the pending component, and its `beforeLoad` did not run on the server.

### Signed-in pages can stay static

- Measured: with Start's `spa.enabled`, `not_found_handling: "single-page-application"` and `run_worker_first: ["/blog", "/blog/*"]`, `/`, `/app` and an unknown deep path were served as a static file, and only `/blog/*` ran the Worker.
- Start writes the shell as `_shell.html`. Cloudflare's fallback serves `index.html`, so the test copied one to the other. A real build needs that step or Start's `outputPath` option (option not tested).
- Static asset requests are free and unlimited. Requests that run the Worker count towards the plan, and over the Free limit they get a 429 ([Static assets billing](https://developers.cloudflare.com/workers/static-assets/billing-and-limitations/)).

### CPU time is the risk

- Workers Free allows 100,000 requests a day and **10 ms of CPU per request**. Waiting on `fetch` does not count ([Limits](https://developers.cloudflare.com/workers/platform/limits/)). Over the limit, the visitor gets [Error 1102](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-1xxx-errors/error-1102/).
- Measured, once warm, minus about 7 ms of local proxy overhead, for a Post of about 8,300 characters:

| Page | CPU per request |
| --- | --- |
| Post, `react-markdown` + `remark-gfm` | about 15 ms |
| Post, `marked` | about 4 to 7 ms |
| Client-only shell | about 3 ms |

- These numbers are rough: a 2.1 GHz shared machine, whole-process CPU, one run of 3 × 400 requests each. Cloudflare's hardware and accounting differ, and a cold start costs more. References, i18n and the real frame would add to them.
- `marked` does not sanitise HTML. The blog spec wants raw HTML disabled, so that must be handled whichever library is used.
- Workers Paid starts at $5 a month and lifts the limit to 30 s by default ([Pricing](https://developers.cloudflare.com/workers/platform/pricing/)). It breaks the $0 rule.

### Caching hides most renders, and the sleeping API

- **Workers Cache** answers from cache without running the Worker. It is on every plan and is switched on with `"cache": { "enabled": true }` ([announcement](https://blog.cloudflare.com/workers-cache/)).
- It follows `Cache-Control`, `stale-while-revalidate` included ([docs](https://developers.cloudflare.com/workers/cache/)). The blog API already sends `public, max-age=300, stale-while-revalidate=86400`; the page would send the same.
- So a page read in the last day is served at once while it refreshes. A page nobody has read for a day waits for the API. That wait is normally short, since an uptime ping keeps the API awake (ADR 0009).
- Not documented on the pages read: what is served when a refresh fails, and whether a deploy empties the cache.
- Once it is on, static asset requests count as Worker requests too, against the same 100,000 a day. At 10 to 50 Users that is not a concern.

### What changes in `apps/web`

- `index.html` goes: the root route renders the document. `Main.tsx` gives way to Start's entries, and `createAppRouter` to a `getRouter` factory called once per request.
- Code that runs at start-up in the browser must not run on the server: `createI18n` sets `document.documentElement.lang` and reads `localStorage`, and the dark-mode script sits in `index.html`.
- **CSP:** `_headers` does not apply to responses a Worker generates ([docs](https://developers.cloudflare.com/workers/static-assets/headers/)), so blog pages need their headers set in code. Start also writes inline scripts that vary per page, so the current hash approach does not cover them. The router has an `ssr.nonce` option for this (seen in its types, not tested).
- `wrangler.jsonc` gains `main` and `nodejs_compat`.
- **Tooling is moving.** Version 2 of `@cloudflare/vite-plugin`, now the default on npm, no longer reads `wrangler.jsonc`: it uses `cloudflare.config.ts` and deploys with `cf` ([v2](https://developers.cloudflare.com/workers/vite-plugin/v2-beta/)). Version 1 still works with today's setup.
- Not checked: the effect on the existing `renderApp` tests.

## Alternatives

| Option | For | Against |
| --- | --- | --- |
| **Start, blog routes only** | One app, one router. The plan in #1 and #31. | CPU limit. Reworks the entry files and CSP. |
| **Prerender at build time** | No CPU limit, no API wait. | Publishing must trigger a build, so a Post appears minutes later. Still needs Start. |
| **Small Worker that fills in `<head>`** | Smallest change. Fixes link previews. | The Post's text still needs JavaScript, so search engines depend on running it. |
| **Separate blog app** | The signed-in app is untouched. | A second app, build and deploy. ADR 0002 chose one app. |

Prerendering and the small Worker were not tested.

## Before deciding

Deploy the throwaway app to a free Cloudflare Worker and read the CPU time it reports. It is the one fact this could not establish.
