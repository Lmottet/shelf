---
status: accepted
---

# One web app for Users and Admins, plus a platform-neutral `@shelf/shared` package for web and mobile

**Context**: The fullstack template ships a separate admin console (`apps/admin`) next to the web app,
and a `packages/shared` package that holds a whole SPA shell (auth, layout, React components). Shelf has
few Admins, and they are also ordinary Users with their own Library. Shelf also has a native mobile
app, built in parallel, which must handle API errors, domain wording, translations and design tokens
the same way as the web app.

**Decision**: There is one web app, `apps/web`, for Users and Admins. Admin pages live under an
Admin-only route in that app, shown only to Admins. The API's 403 stays the real protection. What web
and mobile share is a small, platform-neutral TypeScript package, `@shelf/shared`. It holds:

- one unwrap function from a generated `@shelf/contract` result to the data or a typed `ApiError`,
  with each app supplying what a 401 means for it;
- query keys and `queryOptions` builders, which take the client function as an argument;
- domain helpers (display-name rules, Reading status and Format labels, ISBN helpers);
- the French and English strings for domain terms and API error codes;
- the design tokens as plain CSS (see ADR 0001).

It ships TS source with no build step. It imports nothing from the DOM, Vite or React Native, and it
compiles under both TS 7 and the TS 6 minor version that Expo supports. Screens, routing, storage and
navigation stay in each app.

**Why**: A separate admin app would mean a second sign-in, a second deploy and a second set of
tooling for a handful of placeholder pages. Admins would also have to switch apps to reach their own
Library. The template's shared SPA shell is web-only and can't be used by React Native. A package that
holds only logic, copy and tokens can be used by both apps. It stops the two apps from drifting on what
an error, a label or a colour is, without forcing them to share UI code that doesn't fit both platforms.

## Considered Options

- **A separate admin app, as in the template.** Rejected: a second app, origin and Session to deploy
  and secure, for no isolation gain. The API already enforces the Admin role.
- **The template's `packages/shared` SPA shell.** Rejected: it is DOM and Mantine-bound, so mobile
  can't use it.
- **No shared package, each app writes its own.** Rejected: error handling, display-name rules and
  translations would drift between web and mobile.

## Consequences

- Admin code ships in the same bundle as User code (route-split). Hiding it is a UX choice, not a
  security boundary.
- `@shelf/shared` must stay platform-neutral. CI type-checks it under the Expo TS 6 version too, so a
  TS 7-only feature or a DOM type fails the build.
- New shared concerns (more entities' query options, more strings) go into `@shelf/shared` only when
  both apps need them; app screens keep their own strings and code.

## Amendment (2026-12-21)

- **Domain rules mirrored from the API may land ahead of their first screen.** The ISBN helpers and
  the Reading status and Format label keys are in `@shelf/shared` before either app shows them. They
  copy rules the API already enforces, so there is one place to keep them in step with it, and they
  are tested there. Screen code and app-only strings still wait until both apps need them.
- **The API connection is shared too.** `createApiConnection` holds the late-bound Session hooks and
  the two `unwrap`s, and `queryDefaults` the retry policy. Both apps had written their own and
  drifted (mobile gave up on a cold API after 10 s and retried a 401). Each app still calls the
  contract's `configure` itself, with its own credentials (cookie on the web, bearer on mobile).
- **Shared source imports only types from the contract** (`@shelf/contract/model`), never its client:
  lint enforces it. The fetch types in `types/fetch.d.ts` remain for a query's `AbortSignal` and for
  the tests that hold `unwrap` to the generated responses.

## Amendment (2026-12-28)

- **Query keys and query options land in `@shelf/shared` with the first app that needs them.** The
  mobile app will read the same data once its screens are built, so a key or an option written for a
  web screen goes to shared at once, without waiting for mobile to use it. Screen code and app-only
  strings still wait until both apps need them.
