# AGENTS.md

Vocabulary: `GLOSSARY.md`. Decisions: `docs/adr/`. Workflow: trunk-based, short branches, squash merge to `main`, `ci-ok` required.

## Folder map

- `apps/api/` Rust crate `shelf-api` (axum, lib + `server` bin). `apps/web/` Vite SPA `@shelf/web` for Users and Admins (see "Web and mobile apps"). `apps/mobile/` Expo app `@shelf/mobile` (see the same).
- `packages/contract/` TS contract package `@shelf/contract`; `xtask/` repo automation (`cargo xtask contract`).
- `packages/shared/` `@shelf/shared`, platform-neutral TS for web and mobile (see `docs/adr/0002-one-web-app-and-shared-package.md`).
- `infra/` `SETUP.md`, runbooks, backups, and the release's migration check (`try-migrations.mjs`) and steps (`release.mjs`; both tests run in the Rust job, not `pnpm check`); the Render Blueprint is `render.yaml` at the root. `.github/workflows/` CI.
- Tool versions are declared once (`rust-toolchain.toml`, `.nvmrc`, `packageManager`, `tool@version` or `*_VERSION` under a `# renovate:` comment). Where a copy is unavoidable, a group in `.github/renovate.json5` moves both.
- Root TypeScript tooling: `tsconfig.base.json` (strictness every hand-written package extends), `eslint.rules.mjs` (rule settings every ESLint config spreads), `scripts/tsc.mjs` (runs TS 6 or TS 7 explicitly), `.prettierrc.mjs`.

## TypeScript workspace

- Every string goes in both `fr` and `en`, with identical keys (checked by type and by test), in the owning folder's `i18n/`. Each app's `AGENTS.md` says which language is the fallback.
- Do not align the TypeScript versions: mobile stays on the one Expo supports.
- From the root: `pnpm check` (formatting, lint, type-check, tests in every package), or `pnpm format`, `lint`, `typecheck`, `test` alone. CI runs `pnpm format:check`, so JSON, Markdown, YAML and CSS are formatted too.
- A library used by more than one package takes its version from the `catalog:` in `pnpm-workspace.yaml` (`"zod": "catalog:"`), so the apps never drift. Expo-pinned packages (react, react-native, expo-*) and ESLint stay per package: Expo decides mobile's.
- Two TypeScripts: `@typescript/native` is TS 7 (type-checks), `typescript` is TS 6 (typescript-eslint, and mobile's compiler since Expo supports 6). Call them through `node ../../scripts/tsc.mjs <package>`, never bare `tsc` where both are installed.

## Local checks and CI

This section defines "verified" in this repo. **CI does the checking**, to keep load off this machine: several agents often build here at once. Where a skill says to run the full suite, the whole suite, the project's tests, lint, type-check or clippy, push to a draft pull request and let CI run them.

**Before a push:** regenerate generated files, then run `cargo fmt` and `pnpm format:check` (the `.githooks/pre-push` hook, set up by `pnpm install`, runs the latter too). Clippy, lint and type-check are CI's job, like the suites.

**Locally, run only the tests you are writing or changing**, by name (`cargo nextest run -p shelf-api --locked <name>`, `pnpm --filter @shelf/web test <file>`), or none when the machine is struggling. Rust tests need Postgres running and `DATABASE_URL` set. Build, lint and test with `SQLX_OFFLINE=true`, so the schema of that database does not matter ("Database").

**CI finishes the job.** It runs only on pull requests (drafts included, stacked ones too) and `main`, so a pushed branch with no pull request is unchecked. A push to `main` runs no test suite (its pull request ran them on the same tree); a nightly run of `main` runs everything. Push the branch and open a draft pull request as soon as the checks above pass, without asking; mark it ready once `ci-ok` is green. Until then, say which tests ran locally and that the suite is pending in CI. Merging stays the user's call. `main` requires an up-to-date branch: if it moved, update the branch and wait for `ci-ok` again.

**`ci-ok` is the only check a merge waits for**, never CodeQL (any language). `gh pr checks <n> --watch` waits for every check, CodeQL included, so wait for `ci-ok` alone, with the Bash tool, in the background. A conflicted pull request gets no run and the loop would never end, so check `gh pr view <n> --json mergeable` first:

```sh
until gh pr checks <n> --json name,bucket -q '.[]|select(.name=="ci-ok").bucket' | grep -qE 'pass|fail|cancel'; do sleep 60; done
```

**Asked to merge on green**, turn auto-merge on at once, so that GitHub merges when `ci-ok` passes: `gh pr ready <n> && gh pr merge <n> --auto --squash`. It does not update a branch that fell behind `main`: keep watching until the PR is `MERGED`, and run `gh pr update-branch <n>` when its `mergeStateStatus` is `BEHIND`.

CodeQL's findings are not lost: before opening a pull request, and before reporting one ready to merge, run `gh api 'repos/{owner}/{repo}/code-scanning/alerts?state=open'`, and for an open pull request also `gh pr checks <n>`; tell the user about any open alert or failed CodeQL check there is by then.

**A red CI:** let the run finish, collect every failure (`gh run view <id> --log-failed`), fix them all, run locally just the tests that failed, and push once. The next run checks clippy and type fixes. Once a TypeScript lint has failed, also lint that whole package locally (`pnpm --filter @shelf/web lint`, or `mobile`, `shared`) until it passes, before pushing. A job this machine cannot run (the Docker image) is fixed from its log. Rerun a job unchanged only when the log shows an infrastructure failure.

## API

Modules are flat shared ones and one per entity or feature in `apps/api/src`; dependencies point one way. Adding a module, or a call from one feature module to another: read `docs/agents/api-modules.md` and the `//!` comment of each module you touch.

- Endpoints follow business resources (a Library Item, an Edition, a Loan), and a page composes what it needs from them: no endpoint exists for one page.
- A Library is read by its owner and their Circle only (ADR 0019), its Sittings (ADR 0017) and its Reading and progress history (ADR 0018) by its owner only: a new read of someone else’s data asks `in_circle`. A write, or a query on someone’s own data, names the owner in its WHERE clause (no row: 404).
- Keep `main` thin; no repository traits or service layer without a real need.

## Lock order

Every transaction locks in this order. A step may be skipped, never taken after a later one, and each set of rows is locked in id order.

1. `authors::links::lock`, if it changes an Edition's Authors or an Author's name, or creates a Series by name.
2. Catalogue targets: Editions, then Series, then Authors.
3. Posts, then their Reference rows.
4. Book clubs' rows, one id order for all, then (when an Organiser permission changes) their Users.
5. Meetings, then their Reference and Answer rows (and the User a new Answer names).

Loans and Discord content have their own orders: `docs/agents/api-modules.md`, "Lock order". Read it before writing a transaction that touches Loans, an item's ownership or Discord content, or that locks rows.

## Rules

- The product has two names (`GLOSSARY.md`). **Hexbound** is what a person reads: screens, the Android app's name, bot messages, push texts, the Google consent screen, release titles. **Shelf** (`shelf`) is the technical name, and stays the one for new technical resources too: repository, crates and packages, package id, URL scheme, cookies, buckets, databases, API tokens and keys, and projects at providers (Google Cloud, Sentry, Cloudflare, Expo, …). Where one resource has both, such as a Google Cloud project `shelf` and its consent screen's app name, each takes its own.
- Handlers take only `AuthUser`, `AdminUser` or the explicit `Public` marker.
- `error!` means someone should look at this, `warn!` that it is expected now and then (someone else's outage, a timeout, a refusal); no failure is dropped without one. The message is fixed, what varies goes in fields, and an `error!` whose message covers several causes has a stable `error_kind` (no id or value): failures are grouped by message, route and kind. Where no Problem answers for a database or `ApiError` failure, `error::log_failure!` picks the level. A task that may never be joined is wrapped in `middleware::logging_panic`; a caught panic is logged once, by whoever catches it, with a `panic` field saying what `middleware::panic_message` says, and that line is what Sentry reports.
- A write answers from its own transaction: read what the response needs on that connection, then commit. A handler that commits and then asks the pool can fail after the write happened, and a retry creates it twice. That is why the loaders (`editions::by_ids` and what builds on it) take a `&mut PgConnection`; never call something that takes the pool while holding one (`tests/api/connections.rs` runs writes on a pool of one). The one exception is a Blog Post's edit, which commits before it asks image storage to sweep and reads the Post afterwards; sending it again is harmless.
- Every error is `ApiError` -> `application/problem+json` with a stable `code` and `request_id`. `?` converts `sqlx::Error`; a unique constraint a User can break gets its message from `error::taken(..)` where the statement is written. A new `code` is a `ProblemCode` variant plus its `fr` and `en` message in `@shelf/shared`; a pool with no free connection answers 503 `unavailable`. Use `extract::{Json, Path}`, not axum's. Never leak internals in 5xx bodies.
- What the API itself says to people (Discord bot replies, command descriptions and Meeting posts; push texts) follows `PRODUCT.md` ("UX Principles", "Words on screen"), like the apps. A Problem's `detail` is for developers.
- An `error!` of ours is also a Sentry report (ADR 0015): of the line's fields only `error`, `error_kind` and `panic` leave with it, plus the `user_id` as the event's User where no request names one.
- No PII in logs (no emails, tokens, cookies, notes; user UUIDs only).
- Config is env-only (`config.rs`); add every new variable to `.env.example`.
- Tests drive the real HTTP router. Each new endpoint ships a happy-path test, and a wrong-User test where it touches someone's data (`tests/api/auth/access.rs` already covers not logged in, for every route). Before writing one, read `docs/agents/api-testing.md`.
- Build and test with `--locked`; `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo doc --no-deps` (with `RUSTDOCFLAGS=-D warnings`), `cargo deny check`, `cargo machete`, `typos` and `git ls-files -z '*.toml' | xargs -0 taplo fmt --check` must pass in CI (what CI gates on, at which versions, is in `ci.yml`; what to run first: "Local checks and CI"). CI runs tests with `cargo nextest run`.
- Lints live in `[workspace.lints]` in the root `Cargo.toml`, plus `clippy.toml`; a new crate opts in with `[lints] workspace = true`. `unwrap`/`expect` outside tests only where it guards a real invariant; every `#[allow]` sits on the smallest item. Integration-test helpers are covered by the allow at the top of `tests/api/main.rs`.
- A library module is `pub` only when a test or a binary names it, otherwise `pub(crate)`; the same goes for items, except that a type in a public signature stays `pub` inside its `pub(crate)` module (`ApiError`, `UserId`). A `Debug` impl never prints tokens, cookies, keys, emails, or people's names or notes: write it by hand with `finish_non_exhaustive()`. Public book metadata (titles, Author and Series names) may be printed.
- A file one area reads from another's folders goes in that area's path filter (the `changes` job of `ci.yml`).

## Contract

- Never hand-edit generated files (`openapi.json`, `packages/contract/src/generated/`). The hand-written ky glue is `packages/contract/src/ky-mutator.ts`.
- Any handler or type change that affects the API: run `cargo xtask contract` (needs pnpm; `pnpm install` once) and commit `openapi.json` and the generated TS together with the change. CI regenerates and fails on a diff.
- Every documented handler carries one `#[utoipa::path]` (the two browser redirects of Google sign-in use `Routes::undocumented`); every operation has a doc comment (description), a description on every response, and an explicit `Problem` `$ref` (`application/problem+json`) for errors. `tests/api/contract.rs` checks the descriptions and the `Problem` response.
- Wire rules: UUID v7 string ids, RFC 3339 UTC timestamps, no JSON number above 2^53.
- Generated functions return `{ data, status, headers, request }` (`request`: the method and path asked, for error reports) for every response, including errors: check `status` before using `data`.
- A handler whose name says little on its own (`get`, `list`, `add`) sets `operation_id` to a name that does (`get_edition`, `list_invitations`, `add_library_item`): it becomes the generated function's name, and every app imports from one flat module.
- The contract waits 90 s for an answer by default, since the API host sleeps when idle and takes about a minute to wake.
- The spec is built with no DB or network (`emit-spec` bin) and is not served in production.

## Migrations

Hexbound is in use: production holds members' real data, which a change must not lose or leave inconsistent. A change to what is stored, or to what a stored value means (a new column, a tighter rule, a derived value), says what happens to the rows already there: a migration or backfill, or why none is needed. Where what an old row should get is a product choice, ask the maintainer.

The running release must keep working: expand, then contract.

- A new value for a text enum ships one release before any SQL can produce it.
- A column the previous release writes is dropped two releases later.
- A new migration's version sorts after every merged one.
- Never edit a merged migration.
- After changing SQL or a migration, run `cargo sqlx prepare --workspace` and commit `.sqlx/`.

Writing or changing a migration, or changing what stored data means: read `docs/agents/migrations.md`.

## Database

Setting up Postgres, writing SQL on a branch or writing an API test: read `docs/agents/api-testing.md`.

- The database `.env` names is the dev database and holds `origin/main`'s migrations only: `node scripts/dev-db.mjs` brings it up to date. Never apply a branch's migration to it, since that migration may still be renumbered or edited.
- `#[sqlx::test]` names each test database after the test alone, so two worktrees testing on one server destroy each other's: one test run at a time per server.
- Use `query!`/`query_as!`. Builds without a database use `SQLX_OFFLINE=true`.
- `Clock` lives in `AppState`; never call `now()` on system time elsewhere.

## Auth

- Cookie `shelf_session` (web) or `Authorization: Bearer` (mobile) carry the same opaque Session token; only its SHA-256 lives in `sessions`. A bearer header wins over the cookie. `auth/sessions.rs` holds the Session handlers and SQL (but for `push`'s query of who to reach, which applies its expiry rule with `sessions::live_after`); last use is written at most once an hour, so most reads write nothing.
- `POST /auth/google/mobile` (in the contract) takes `{id_token, nonce?}` and returns `{token, expires_at}` for a `mobile` Session. It uses the same verification as the web callback (`GoogleSignIn` in `auth/google.rs`: jsonwebtoken + cached JWKS, not `openidconnect`) with audience `[GOOGLE_MOBILE_AUD]`. All refusals are one 401 after the ~300 ms floor, but for a disabled User's own Google account: 403 `user_disabled` on mobile, `/login?error=disabled` on the web. Google being unreachable is not a refusal: 502 on mobile, `/login?error=unavailable` on the web, decided before any User or Invitation is looked up. It is the only unsafe route exempt from the Origin check besides bearer calls.
- Register every route in `router::routes`, under a `Policy` (`access.rs`): it says who may call, and which limits and Origin check apply. The policy is enforced before the handler runs and writes 400/401/403/429/500/503, and 413/415/422 where there is a body, into the contract, so `#[utoipa::path]` lists only what is specific to the endpoint. A route without a policy, or a handler taking `AuthUser` on an open route, answers 500.
- Unsafe methods need the web `Origin` unless bearer-authenticated. `/auth/*` has a per-IP limiter and every route except `/healthz` and `/healthz/bot` (`Policy::PROBE`, also left out of the request log) a global per-IP one (burst 50, 10 req/s); the client IP is `CF-Connecting-IP` (set by Cloudflare, in front of Render), else the rightmost `X-Forwarded-For`. ISBN lookup has a per-User limiter.

## Web and mobile apps

- Changing `apps/web` or `packages/shared`: read `apps/web/AGENTS.md`.
- Changing, building, releasing or updating `apps/mobile`: read `apps/mobile/AGENTS.md`.
