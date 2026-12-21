# AGENTS.md

Vocabulary: `GLOSSARY.md`. Decisions: GitHub issue #1 (spec) and its sub-issues. Workflow: trunk-based, short branches, squash merge to `main`, `ci-ok` required.

## Folder map

- `apps/api/` Rust crate `shelf-api` (axum, lib + `server` bin). `apps/web/`, `apps/mobile/` reserved, empty.
- `packages/contract/` TS contract package `@shelf/contract`; `xtask/` repo automation (`cargo xtask contract`).
- `packages/shared/` `@shelf/shared`, platform-neutral TS for web and mobile (see `docs/adr/0002-one-web-app-and-shared-package.md`).
- `infra/` Render Blueprint, `SETUP.md`, runbooks. `.github/workflows/` CI.

## API modules

Flat shared modules in `apps/api/src`: `config`, `error`, `state`, `router`, `middleware`, `access` (route policies), `extract` (`Json`/`Path` that answer `ApiError`), `ratelimit`, `clock`, `db`, `openapi` and `auth/` (Google sign-in, Sessions, extractors). `lookup/` is one deep module: `IsbnLookup` owns the source order, limits, deadline, provider clients and what is held in memory, and its handlers only translate. One module per entity or feature (`libraries`, `editions`, `items`, `readings`, `tags`, `lookup`, `invitations`, `users`) holding its handlers, SQL and types. Shared pieces sit in the lowest module that needs them, so dependencies point one way: `items` owns `ReadingStatus` and the reads of an item, and `libraries`, `readings` and `tags` use them. A query on someone's own data names the owner in its WHERE clause (no row: 404); `editions::edition_query!` is the only column list of an Edition. Text enums derive `sqlx::Type`; select them as `col AS "col: Enum"` and bind them as `value as Enum`. Keep `main` thin; no repository traits or service layer without a real need.

## Rules

- Handlers take only `AuthUser`, `AdminUser` or the explicit `Public` marker.
- Every error is `ApiError` -> `application/problem+json` with a stable `code` and `request_id`. `?` converts `sqlx::Error`; a unique constraint a User can break gets its message in `error::TAKEN`. Use `extract::{Json, Path}`, not axum's. Never leak internals in 5xx bodies.
- No PII in logs (no emails, tokens, cookies, notes; user UUIDs only).
- Config is env-only (`config.rs`); add every new variable to `.env.example`.
- Tests drive the real HTTP router (`tower::ServiceExt::oneshot`) from `apps/api/tests/api`: one binary, one file per module, `support` for the harness. Each new endpoint ships a happy-path test, a not-logged-in test and a wrong-User test.
- Migrations must work with the previous release still running (expand, then contract). "Same columns" is not enough: a new value the previous binary decodes into an enum (a text enum column, a view's CASE) makes it answer 500. Ship the enum variant one release before any SQL can produce it. Never edit a migration once merged (sqlx checks its checksum); `…200000_reading_status_abandoned.sql` broke this rule harmlessly, only because it shipped before the first deploy. A migration that moves data gets a test that seeds the previous schema: `#[sqlx::test(migrations = false)]` with `support::migrations::{before, rest}` (example in `tests/api/libraries.rs`). CI lints new migrations with squawk (`.squawk.toml`) and refuses a change to a merged one.
- Build and test with `--locked`; `cargo fmt`, `cargo clippy -- -D warnings`, `cargo deny check` must pass.

## Contract

Added with the contract-pipeline ticket: never hand-edit generated files; regenerate with `cargo xtask contract` and commit `openapi.json` and the generated TS together with any handler or type change.

- Never hand-edit generated files (`openapi.json`, `packages/contract/src/generated/`). The hand-written ky glue is `packages/contract/src/ky-mutator.ts`.
- Any handler or type change that affects the API: run `cargo xtask contract` (needs pnpm; `pnpm install` once) and commit `openapi.json` and the generated TS together with the change. CI regenerates and fails on a diff.
- Every handler carries one `#[utoipa::path]` and is registered in `router::routes`; every operation has a doc comment (description), a description on every response, and an explicit `Problem` `$ref` (`application/problem+json`) for errors. `tests/api/contract.rs` enforces this.
- Wire rules: UUID v7 string ids, RFC 3339 UTC timestamps, no JSON number above 2^53, errors are `Problem` bodies with a stable `code` and `request_id`.
- Generated functions return `{ data, status, headers }` for every response, including errors: check `status` before using `data`.
- The spec is built with no DB or network (`emit-spec` bin) and is not served in production.

## Database and tests

- Local Postgres 18 (matches Neon), role/password/db `shelf`: `docker compose up -d db` (port 5432), or on a machine without Docker a portable Postgres 18 cluster (`initdb -U shelf`, `pg_ctl -o "-p 5433" start`). `.env` holds the `DATABASE_URL` that matches the machine; read it before assuming a port. Then `cargo sqlx migrate run` from `apps/api`. The pool is lazy; the app and `/healthz` work with Postgres down.
- Use `query!`/`query_as!`. After changing any SQL or migration run `cargo sqlx prepare --workspace` and commit `.sqlx/`; CI runs `--check`. Builds without a DB use `SQLX_OFFLINE=true`.
- Tests: `#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]` gives a fresh database per test; `TestApp::new(pool)` (in `tests/api/support`) gives the Router, pool, `Clock` (adjustable) and a wiremock `mock` server whose URL fills `config`'s external base URLs. `Clock` lives in `AppState`; never call `now()` on system time elsewhere.

## Auth

- Cookie `shelf_session` (web) or `Authorization: Bearer` (mobile) carry the same opaque Session token; only its SHA-256 lives in `sessions`. A bearer header wins over the cookie. Session expiry uses `Clock`, never system time. `auth/sessions.rs` holds all Session SQL and handlers; last use is written at most once an hour, so most reads write nothing.
- `POST /auth/google/mobile` (in the contract) takes `{id_token, nonce?}` and returns `{token, expires_at}` for a `mobile` Session. It uses the same `google::verify_id_token` as the web callback (jsonwebtoken + cached JWKS, not `openidconnect`; see `infra/SETUP.md`) with audience `[GOOGLE_MOBILE_AUD]`. All refusals are one 401 after the ~300 ms floor. Google being unreachable is not a refusal: 502 on mobile, `/login?error=unavailable` on the web, decided before any User or Invitation is looked up. It is the only unsafe route exempt from the Origin check besides bearer calls.
- Register every route in `router::routes`, under a `Policy` (`access.rs`): it says who may call, and which limits and Origin check apply. The policy is enforced before the handler runs and writes 400/401/403/429/500 into the contract, so `#[utoipa::path]` lists only what is specific to the endpoint. A route without a policy, or a handler taking `AuthUser` on an open route, answers 500.
- Unsafe methods need the web `Origin` unless bearer-authenticated. `/auth/*` has a per-IP limiter and every route except `/healthz` a global per-IP one (burst 50, 10 req/s); the client IP is the rightmost `X-Forwarded-For`. `TestApp::new` loosens both; ISBN lookup has a per-User limiter.
- Tests: `TestApp::new` uses a generous auth limiter, `TestApp::strict` the real one. `FakeGoogle` (tests/api/support/google.rs) signs ID tokens with a throwaway RSA key kept in `tests/api/support/` (not a secret) and plays JWKS and the token endpoint, PKCE check included. `users(pool)` gives a `TestApp` with an Admin and two Users signed in; `bearer_for` adds more.
- The `users` trigger blocks deleting or demoting an Admin; a manual SQL demote must disable it first.
