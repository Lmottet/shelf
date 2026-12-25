# AGENTS.md

Vocabulary: `GLOSSARY.md`. Decisions: `docs/adr/`, GitHub issue #1 (spec) and its sub-issues. Workflow: trunk-based, short branches, squash merge to `main`, `ci-ok` required.

## Folder map

- `apps/api/` Rust crate `shelf-api` (axum, lib + `server` bin). `apps/web/` Vite SPA `@shelf/web` for Users and Admins (see "Web app"). `apps/mobile/` Expo app `@shelf/mobile` (see "Mobile app").
- `packages/contract/` TS contract package `@shelf/contract`; `xtask/` repo automation (`cargo xtask contract`).
- `packages/shared/` `@shelf/shared`, platform-neutral TS for web and mobile (see `docs/adr/0002-one-web-app-and-shared-package.md`).
- `infra/` `SETUP.md`, runbooks, backups, and the release's migration check (`try-migrations.mjs`; its test runs in the Rust job, not `pnpm check`); the Render Blueprint is `render.yaml` at the root. `.github/workflows/` CI.
- Tool versions are declared once (`rust-toolchain.toml`, `.nvmrc`, `packageManager`, `tool@version` or `*_VERSION` under a `# renovate:` comment). Where a copy is unavoidable, a group in `.github/renovate.json5` moves both.
- Root TypeScript tooling: `tsconfig.base.json` (strictness every package extends), `eslint.rules.mjs` (rule settings every ESLint config spreads), `scripts/tsc.mjs` (runs TS 6 or TS 7 explicitly), `.prettierrc.mjs`.

## TypeScript workspace

- From the root: `pnpm check` (formatting, lint, type-check, tests in every package), or `pnpm format`, `lint`, `typecheck`, `test` alone. CI runs `pnpm format:check`, so JSON, Markdown, YAML and CSS are formatted too.
- A library used by more than one package takes its version from the `catalog:` in `pnpm-workspace.yaml` (`"zod": "catalog:"`), so the apps never drift. Expo-pinned packages (react, react-native, expo-*) and ESLint stay per package: Expo decides mobile's.
- Two TypeScripts: `@typescript/native` is TS 7 (type-checks), `typescript` is TS 6 (typescript-eslint, and mobile's compiler since Expo supports 6). Call them through `node ../../scripts/tsc.mjs <package>`, never bare `tsc` where both are installed.

## Local checks and CI

This section defines "verified" in this repo. Where a skill says to run the full suite, the whole suite or the project's tests, run what this section selects: the tests your change can break, leaving the rest to CI.

**Always, before a push:** regenerate generated files, run `cargo fmt` and `pnpm format:check`, and lint and type-check what you touched (`cargo clippy --workspace --all-targets --locked -- -D warnings`; `pnpm lint`, `pnpm typecheck`).

**Tests** follow the paths in your diff against the pull request's base, leaving out Markdown and generated files. Rust tests need Postgres running and `DATABASE_URL` set ("Database and tests").

The **full run** is for a diff touching any of:

- migrations;
- manifests, lockfiles, toolchain files, root TypeScript or lint config, `clippy.toml`, `.config/`, `.cargo/`, `ci.yml`;
- in `apps/api/src`: `config`, `state`, `middleware`, `access`, `extract`, `ratelimit`, `clock`, `db`, `shutdown`, `email`, `isbn`, `users`, `auth/`, `bin/`;
- changed or removed lines in `router.rs`, `lib.rs`, `ids.rs`, `error.rs`, `openapi.rs`, `tests/api/main.rs` or `tests/api/support/`. Lines only added there (registering a feature) keep the run targeted and add `access::`.

Otherwise the run is **targeted**, the union of what you touched:

- `apps/web/`: `pnpm --filter @shelf/web test`. `apps/mobile/`: the same for `@shelf/mobile`. `packages/`: `pnpm test`.
- An API feature module: its own tests, `contract::`, and the tests of every other feature module that uses it (`grep -rlE '\b<module>::' apps/api/src`; a hit under `auth/` adds `auth::`). `items` also runs `libraries::` and `tags::`, which test it.
- An API test file: its module. A lookup fixture: `lookup::`. `rule-examples.json`: also `rule_examples::` and `meetings::`. `infra/scrub.sql` or `pull-prod.sh`: `prod_copy::`. `infra/try-migrations*`: `node --test infra/try-migrations.test.mjs`.

Pass all the Rust modules to one command, for example for `readings.rs`:

```sh
cargo nextest run -p shelf-api --locked readings:: contract::
```

A full run covers what the `changes` job in `ci.yml` selects for the diff (about 7 minutes plus compiling when that is everything):

```sh
# rust
cargo nextest run --workspace --locked
cargo test --doc --workspace --locked
node --test infra/try-migrations.test.mjs
# shared, web, mobile
pnpm test
```

**CI finishes the job.** It runs only on pull requests and `main`, so a pushed branch with no pull request is unchecked: until `ci-ok` is green, report "targeted tests pass, full suite pending in CI". Ask before opening the pull request; that approval covers the fix pushes below.

**A red CI** puts the branch on the full run for the rest of its life:

1. Let the run finish and collect every failure (`gh run view <id> --log-failed`).
2. Fix, then loop locally until the full run and each failed job's command (in `ci.yml`) pass together.
3. Push once.

A job this machine cannot run (the Docker image) is fixed from its log. Rerun a job unchanged only when the log shows an infrastructure failure.

## API modules

Flat shared modules in `apps/api/src`: `config`, `error`, `state`, `router`, `middleware`, `access` (route policies), `extract` (`Json`/`Path`/`Query` that answer `ApiError`), `ratelimit`, `clock` (now, today in Europe/Paris, and a Paris date and hour as an instant), `day` (a calendar date and its `YYYY-MM-DD` wire shape), `language` (`fr | en`: a Post's and a User's), `text` (what typed and provider strings must fit), `db`, `openapi`, `shutdown`, `memory` (logs the process's resident memory), `timer` (the one timer for timed jobs: it calls a fixed list of jobs, each answering when it is next due), `typeahead` (the one matching and ordering rule for suggesting names), `storage` (R2 through its S3 API: keys only, signed at a given time) and `auth/` (Google sign-in, Sessions, extractors). `discord/` is the bot (ADR 0006): every gateway event goes through `discord::Intake`, which the connection feeds without ever waiting (Guild writes are queued, in order, and retried) and which tests call through `discord::handle_event`, one Intake for one event's JSON, and `AppState::discord` is what handlers may ask it. `lookup/` is one deep module: `IsbnLookup` owns the source order, limits, deadline, provider clients and what is held in memory, and its handlers only translate. `authors::links` owns an Edition's ordered Authors (matching, link writes) and never imports `editions`, which builds on it; `series::memberships` does the same for Series memberships. `blog/` is a folder split by concern: `blog::view` is the one place a Post's Admin view is built, `blog::public` the one place what anyone reads of it is, `blog::lifecycle` publishes, `blog::images` holds a Post's images and Poster and the sweep (the only caller of `storage`), `blog::tokens` turns the image URLs of a body into stored tokens and back, and `blog::references` owns a Post's References; it builds its Edition cards with `editions::by_ids` and reads Series and Author names with its own SQL, never calling `series` or `authors`. The Author and Series merges call `blog::references::repoint` in their transaction, and their deletions `blog::references::lock_posts` before the cascade, the only `authors` → `blog` and `series` → `blog` edges; the Author ones are in the `authors` handlers, since `links` sits below `editions` and so below `blog`. A Library Item's row is locked before its Loans' rows (the direction a removal cascades): whatever starts or reopens a Loan, or changes an item's ownership, takes `items::lock_own_item` first. Lock order, for every transaction: catalogue targets, then Posts, then their Reference rows, then Meetings, then their Reference and Answer rows (and the User a new Answer names), each set of rows in id order. A step may be skipped, never taken after a later one: nothing locks a target or a Post while holding a Meeting. Library Items and Loans have their own order (see `loans` below), which removing a User keeps. One exception is accepted: removing a User locks the User, then, through `ON DELETE SET NULL`, the Meetings they announced; only a former Admin, demoted by hand, has any. `push` owns the push tokens phones register (one per mobile Session, gone with it or when Expo says the phone is gone), the Expo client and the tickets awaiting their receipts (in memory), and reads `auth::sessions` for the expiry rule that picks recipients; it takes Users, a text per language, a channel and a payload, and names no feature module. `stats` owns the Reading goal, the only thing it stores: stats, the Streak and Badges are computed on demand from the other modules' tables in its own SQL, the own and viewed routes sharing one implementation (`Subject`, gated by `libraries::read_one`), with daily page gains worked out by one pure function for both stats and Badges; nothing depends on it. `progress` owns Progress entries, their unit, bounds and percentage, and the batch read of current positions; it depends only on `editions` (Format and Length), names the owner in its own SQL (except that batch read, which also serves a viewed Library: its caller decides whose) and never calls `items` or `readings`, so that both may call it. One module per entity or feature (`authors`, `blog`, `series`, `libraries`, `editions`, `items`, `loans`, `progress`, `readings`, `tags`, `quotes`, `meetings`, `lookup`, `invitations`, `users`, `push`, `stats`) holding its handlers, SQL and types. Shared pieces sit in the lowest module that needs them, so dependencies point one way: `items` owns `ReadingStatus` and everything that answers with items (a viewed Library, a Tag applied to one). It asks `libraries` whether a Library may be read, `tags` for an item's Tags and `progress` for current positions; `readings` uses `items`, `progress` and `editions` (to fill the Length given when a Reading starts), and neither `libraries` nor `tags` uses `items`. `quotes` uses `items` (the own-item and item-in-Library checks, the notes cap its comment shares), `libraries` (whether a viewer may read a Library) and `editions` (the books in an owner's list of Quotes), and no module uses `quotes`. `loans` owns the `loans` table and every Loan handler; it uses `items` (`Ownership`, the owner's item check and row lock, `borrow` for "add as borrowed", the owner's item shape), `editions` and `users` (`UserName`), and no module uses it. `items` reads the table itself, in its own SQL, for `lent` and to refuse an ownership change while the item has an open Loan or is the borrower's item linked to one. A borrower reading, returning or leaving a Loan that names them, or adding its Edition, is the one exception to the visibility gate: those queries name the borrower in their own WHERE clause, never go through `libraries::read`, and take nothing of the lender's item but its Edition. Loan writes lock the User a Loan names, then item rows in id order, then Loans; where the Loan says which item or Edition, it is read unlocked first and checked again once locked. A reopen also looks at the linked item with the Loan held, for a link made since it read: that lock never waits (`SKIP LOCKED`). Removing a User keeps that order: it locks them, then (the `users_keep_borrower_name` trigger) their items and the Loans on those items or naming them, each set in id order, before anything is changed. `meetings` is a folder: `meetings::write` holds the Admin writes and keeps the notification columns (`schedule_set_at`, `changed_at` and its flags), and `meetings::answers` owns the Answers and builds what says who is coming (the counts, `my_answer`, the lists), writing under the same Meeting row lock; `meetings::notifications` owns which pushes are due, to whom, their claims and their fr/en wording, and calls `push`. Dependencies go `timer` → `meetings` → `push`, and `timer` → `push` for the receipts: a write wakes the timer through `AppState::timer_wake`, never through `timer`. `meetings::references` owns a Meeting's References; like `blog::references` it builds its Edition cards with `editions::by_ids` and reads Series names, and the title or name a push gives, with its own SQL. A Meeting write holds the Reference targets before it locks the Meeting. The Series merge calls `meetings::references::repoint` and the Series deletion `meetings::references::lock_meetings`, each after the `blog` call: the only `series` → `meetings` edge. A query on someone's own data names the owner in its WHERE clause (no row: 404); `editions::edition_query!` is the only column list of an Edition, and `editions::by_ids` the only place an `Edition` is built: other reads and writes find the id and load through it. Text enums derive `sqlx::Type`; select them as `col AS "col: Enum"` and bind them as `value as Enum`. Keep `main` thin; no repository traits or service layer without a real need.

## Rules

- Handlers take only `AuthUser`, `AdminUser` or the explicit `Public` marker.
- Every error is `ApiError` -> `application/problem+json` with a stable `code` and `request_id`. `?` converts `sqlx::Error`; a unique constraint a User can break gets its message from `error::taken(..)` where the statement is written. A new `code` is a `ProblemCode` variant plus its `fr` and `en` message in `@shelf/shared`; a pool with no free connection answers 503 `unavailable`. Use `extract::{Json, Path}`, not axum's. Never leak internals in 5xx bodies.
- No PII in logs (no emails, tokens, cookies, notes; user UUIDs only).
- Config is env-only (`config.rs`); add every new variable to `.env.example`.
- Tests drive the real HTTP router (`tower::ServiceExt::oneshot`) from `apps/api/tests/api`: one binary, one file per module (a folder once it grows: `auth/`, `lookup/`), `support` for the harness. Each new endpoint ships a happy-path test, a not-logged-in test and a wrong-User test. `support::send` holds every answer to the contract, and fails on a method and path the contract does not have; what is deliberately outside it (test-only routes, preflights, unknown routes) goes through `send_unchecked`.
- Migrations must work with the previous release still running (expand, then contract). "Same columns" is not enough: a new value the previous binary decodes into an enum (a text enum column, a view's CASE) makes it answer 500. Ship the enum variant one release before any SQL can produce it. A column the previous release writes is dropped two releases later: first a release that stops writing it (the column keeps a default), then the drop. Never edit a migration once merged (sqlx checks its checksum); `…200000_reading_status_abandoned.sql` broke this rule harmlessly, only because it shipped before the first deploy. A migration that moves data gets a test that seeds the previous schema: `#[sqlx::test(migrations = false)]` with `support::migrations::{before, rest}` (example in `tests/api/libraries.rs`). On a pull request that changes migrations (or `ci.yml`), CI's `previous-release` job runs the base commit's API tests against them. It covers what those tests do with data the old code writes: a renamed, dropped or newly required column, say. It does not cover a new enum value no old test makes the new SQL produce, anything the old tests never call, locks under live traffic, or old web and mobile clients. A test that inventories the schema (`prod_copy`) says nothing about the running release and is excluded there. A red job can also be an old test that no longer holds although production would be fine. CI lints new migrations with squawk (`.squawk.toml`) and refuses a change to a merged one.
- Build and test with `--locked`; `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo doc --no-deps` (with `RUSTDOCFLAGS=-D warnings`), `cargo deny check`, `cargo machete`, `typos` and `git ls-files -z '*.toml' | xargs -0 taplo fmt --check` must pass in CI (versions: the `hygiene` job in `ci.yml`; what to run first: "Local checks and CI"). CI runs tests with `cargo nextest run`; name a test that asserts real elapsed time `timing_…`, and `.config/nextest.toml` runs it alone.
- Lints live in `[workspace.lints]` in the root `Cargo.toml`, plus `clippy.toml`; a new crate opts in with `[lints] workspace = true`. No `unsafe`. No `unwrap`/`expect` outside tests unless it guards a real invariant; every `#[allow]` sits on the smallest item and carries a `reason`. Integration-test helpers are covered by the allow at the top of `tests/api/main.rs`.
- A library module is `pub` only when a test or a binary names it, otherwise `pub(crate)`; the same goes for items, except that a type in a public signature stays `pub` inside its `pub(crate)` module (`ApiError`, `UserId`). A `Debug` impl never prints tokens, cookies, keys, emails, or people's names or notes: write it by hand with `finish_non_exhaustive()`. Public book metadata (titles, Author and Series names) may be printed.
- CI skips a job on a pull request when its paths did not change (the `changes` job in `ci.yml` alone decides): a file one area reads from another's folders goes in that area's filter.

## Contract

- Never hand-edit generated files (`openapi.json`, `packages/contract/src/generated/`). The hand-written ky glue is `packages/contract/src/ky-mutator.ts`.
- Any handler or type change that affects the API: run `cargo xtask contract` (needs pnpm; `pnpm install` once) and commit `openapi.json` and the generated TS together with the change. CI regenerates and fails on a diff.
- Every handler carries one `#[utoipa::path]` and is registered in `router::routes`; every operation has a doc comment (description), a description on every response, and an explicit `Problem` `$ref` (`application/problem+json`) for errors. `tests/api/contract.rs` enforces this.
- Wire rules: UUID v7 string ids, RFC 3339 UTC timestamps, no JSON number above 2^53, errors are `Problem` bodies with a stable `code` and `request_id`.
- Generated functions return `{ data, status, headers }` for every response, including errors: check `status` before using `data`.
- A handler whose name says little on its own (`get`, `list`, `add`) sets `operation_id` to a name that does (`get_edition`, `list_invitations`, `add_library_item`): it becomes the generated function's name, and every app imports from one flat module.
- The contract waits 90 s for an answer by default, since the API host sleeps when idle and takes about a minute to wake.
- The spec is built with no DB or network (`emit-spec` bin) and is not served in production.

## Mobile app

`apps/mobile/` is an Expo app (SDK 58, React Native, expo-router), Android only for now. Toolchain and local builds: `apps/mobile/README.md`.

- Folders: `app/` routes only (thin files re-exporting screens); `src/api/` the one API connection (`connectApi`, `unwrap`, and `connection`, the shared `createApiConnection` the Session attaches to); `src/session/` the Session store (`session.ts`, tested through `session.test.ts` with fake Google, `fetch` and secure store), its real adapters, and the functions screens call (`signIn`, `signOut`, `chooseDisplayName`, `bootstrap`); the Session is Me's one owner on mobile; `src/config/` build variants and startup env validation; `src/features/<feature>/` screens plus their `strings.ts`; `src/components/ui/` react-native-reusables copies (owned, edit freely); `src/components/` the app's own shared pieces (`Screen`); `src/i18n/` i18next setup; `src/lib/` app-wide singletons and helpers (`query-client`, `cn`); `src/test/` test fakes (Google, secure store, `deferred`); `scripts/` Node build scripts (typed-routes generation, production update publishing, with their tests); `src/global.css` Uniwind with the shared tokens.
- Commands: `pnpm --filter @shelf/mobile <script>` with `start`, `android`, `typecheck`, `lint`, `test`, `run doctor` (`run`: bare `doctor` is pnpm's own).
- Call the API only through `@shelf/contract`'s generated functions wrapped in `unwrap` from `@/api`; errors are `@shelf/shared`'s `ApiError`. Shared logic (query keys, validation, error messages) comes from `@shelf/shared`; no app copies. A key only this app uses (e.g. `healthz`) may stay local until the web app needs it too.
- No silent re-authentication: any 401 on an authenticated call ends the Session (token, query cache and cached Me cleared, sign-in with "session ended"), and nothing signs the User back in without the picker, so a revoked Session stays revoked. Only the sign-in exchange and logout use the connection's `unwrapQuiet`, because their 401 means something else.
- Every string goes in both `fr` and `en` with identical keys: French is the reference (`en` `satisfies TranslationsOf<typeof fr>`, and a test checks); use `GLOSSARY.md` terms in copy. Shared `domain`/`errors` namespaces come from `@shelf/shared`. English is the fallback on mobile, French on the web, on purpose.
- TypeScript is pinned to 6.0.x, the version Expo supports; do not align it with the contract's TS 7. Expo SDK packages are pinned to the versions `expo install --check` expects.
- `android/` and `ios/` are generated (`expo prebuild`) and gitignored; native config lives in `app.config.ts`.

## Database and tests

- Local Postgres 18 (matches Neon), role/password/db `shelf`: `docker compose up -d db` (port 5432), or on a machine without Docker a portable Postgres 18 cluster (`initdb -U shelf`, `pg_ctl -o "-p 5433" start`). `.env` holds the `DATABASE_URL` that matches the machine; read it before assuming a port. Then `cargo sqlx migrate run` from `apps/api`. The pool is lazy; the app and `/healthz` work with Postgres down.
- Use `query!`/`query_as!`. After changing any SQL or migration run `cargo sqlx prepare --workspace` and commit `.sqlx/`; CI runs `--check`. Builds without a DB use `SQLX_OFFLINE=true`.
- Tests: `#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]` gives a fresh database per test; `TestApp::new(pool)` (in `tests/api/support`) gives the Router, pool, `Clock` (adjustable) and a wiremock `mock` server whose URL fills `config`'s external base URLs. `Clock` lives in `AppState`; never call `now()` on system time elsewhere.

## Auth

- Cookie `shelf_session` (web) or `Authorization: Bearer` (mobile) carry the same opaque Session token; only its SHA-256 lives in `sessions`. A bearer header wins over the cookie. Session expiry uses `Clock`, never system time. `auth/sessions.rs` holds all Session SQL and handlers; last use is written at most once an hour, so most reads write nothing.
- `POST /auth/google/mobile` (in the contract) takes `{id_token, nonce?}` and returns `{token, expires_at}` for a `mobile` Session. It uses the same `google::verify_id_token` as the web callback (jsonwebtoken + cached JWKS, not `openidconnect`; see `infra/SETUP.md`) with audience `[GOOGLE_MOBILE_AUD]`. All refusals are one 401 after the ~300 ms floor. Google being unreachable is not a refusal: 502 on mobile, `/login?error=unavailable` on the web, decided before any User or Invitation is looked up. It is the only unsafe route exempt from the Origin check besides bearer calls.
- Register every route in `router::routes`, under a `Policy` (`access.rs`): it says who may call, and which limits and Origin check apply. The policy is enforced before the handler runs and writes 400/401/403/429/500/503 into the contract, so `#[utoipa::path]` lists only what is specific to the endpoint. A route without a policy, or a handler taking `AuthUser` on an open route, answers 500.
- Unsafe methods need the web `Origin` unless bearer-authenticated. `/auth/*` has a per-IP limiter and every route except `/healthz` and `/healthz/bot` (`Policy::PROBE`, also left out of the request log) a global per-IP one (burst 50, 10 req/s); the client IP is the rightmost `X-Forwarded-For`. `TestApp::new` loosens both; ISBN lookup has a per-User limiter.
- Tests: `TestApp::new` uses a generous auth limiter, `TestApp::strict` the real one. `FakeGoogle` (tests/api/support/google.rs) signs ID tokens with a throwaway RSA key kept in `tests/api/support/` (not a secret) and plays JWKS and the token endpoint, PKCE check included. `users(pool)` gives a `TestApp` with an Admin and two Users signed in; `bearer_for` adds more.
- The `users` trigger blocks deleting or demoting an Admin; a manual SQL demote must disable it first.

## Web app

`apps/web` (`@shelf/web`) is one Vite SPA for Users and Admins: React 19, TanStack Router (file routes) and Query, Tailwind v4 + shadcn/ui, i18next. `packages/shared` (`@shelf/shared`) is the platform-neutral TS both apps import (ADRs 0001, 0002).

- `apps/web/src`: `routes/` TanStack file routes (`routeTree.gen.ts` is generated by the Vite plugin; commit it, never edit it). `features/<feature>/` screens and their parts. `components/ui/` shadcn components. `components/` app frame and app-level pieces (`CenteredPage`, `ErrorAlert`, `LanguageSwitcher`, `frame/`). `lib/` configured singletons and factories: `env` (zod-checked `VITE_API_URL`), `api` (the connection + `unwrap`), `session` (the Session: `meQuery`, the signed-in guard, what a 401 and sign-out do), `return-path`, `query-client`, `i18n`, `router`, `cn`. `strings.ts` next to each feature (and `components/strings.ts` for the frame) holds its i18next namespace. `test/` the harness.
- `packages/shared/src`: `api-error` (`ApiError`, `createUnwrap`), `api-connection` (`createApiConnection`, `isUnauthorized`, the shared query retry policy `queryDefaults`), `queries` (keys, query options), `me` (display-name rule and refusal, `nameToShow`, `isAdmin`), `isbn`, `club` (the club time zone and the push channel ids the API uses), `i18n` + `locales/` (`domain`, `errors` namespaces, `languages`, `TranslationsOf`), `tokens.css`. Shared source imports only types from the contract (`@shelf/contract/model`); calling the API is the apps' job.
- Commands, from the repo root: `pnpm install` once; `pnpm --filter @shelf/web dev` (port 5173; needs `apps/web/.env.local`, see `.env.example`), `lint`, `typecheck` (TS 7), `test`, `build`. Shared: the same plus `typecheck:ts6` (Expo's TS). See "TypeScript workspace" for the two compilers.

### Rules

- Data access only through the contract's generated functions wrapped in `unwrap` from `lib/api.ts`, and query keys/options from `@shelf/shared`. No raw `fetch`/`ky`, no dev proxy.
- A rule `@shelf/shared` copies from the API (display name, ISBN, push channel ids) is held to `packages/shared/src/rule-examples.json`, which the Rust and the TypeScript tests both run: change its examples with the rule.
- `@shelf/shared` imports no DOM, Vite, React or React Native code (lint and tsconfig enforce it); platform behaviour is injected by the app (e.g. `onUnauthorized`).
- `tokens.css` holds plain CSS variables only. The Tailwind `@theme inline` mapping lives in `apps/web/src/index.css`. Dark mode is the `.dark` class, following `prefers-color-scheme`.
- Every string is translated in `fr` and `en`, in the feature's own `strings.ts` (identical keys; `en` `satisfies TranslationsOf<typeof fr>`). Domain terms and API error messages come from the shared `domain`/`errors` namespaces. French is the fallback.
- shadcn components are added with `pnpm dlx shadcn@latest add <name>` from `apps/web` (never `init`: it would overwrite the tokens) and then owned and edited in place.
- Copy uses GLOSSARY terms (User, Library, Library Item, Reading status...).
- Tests drive the app's HTTP boundary: `renderApp(path, { languages })` (`src/test/render-app.tsx`) renders the real router, query client and i18n; MSW plays the API with contract-typed builders (`src/test/api.ts`: `apiUrl`, `aMe`, `aProblem`, `meHandler`). Unhandled requests fail. Assert what a User sees and `router.state.location`; no snapshots, no mocking of app modules.
- Filenames: `.tsx` components PascalCase, other `.ts` kebab-case; `routes/` follows TanStack, `components/ui/` keeps shadcn's names.
