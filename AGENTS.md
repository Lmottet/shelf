# AGENTS.md

Vocabulary: `GLOSSARY.md`. Decisions: GitHub issue #1 (spec) and its sub-issues. Workflow: trunk-based, short branches, squash merge to `main`, `ci-ok` required.

## Folder map

- `apps/api/` Rust crate `shelf-api` (axum, lib + `server` bin). `apps/web/`, `apps/mobile/` reserved, empty.
- `packages/contract/` TS contract package `@shelf/contract`; `xtask/` repo automation (`cargo xtask contract`).
- `infra/` Render Blueprint, `SETUP.md`, runbooks. `.github/workflows/` CI.

## API modules

Flat shared modules in `apps/api/src`: `config`, `error`, `state`, `router`, `middleware`, `auth` (later `openapi`). One module per entity (`libraries`, `editions`, `items`, `tags`) holding its handlers, SQL and types. Keep `main` thin; no repository traits or service layer without a real need.

## Rules

- Handlers take only `AuthUser`, `AdminUser` or the explicit `Public` marker.
- Every error is `ApiError` -> `application/problem+json` with a stable `code` and `request_id`. Never leak internals in 5xx bodies.
- No PII in logs (no emails, tokens, cookies, notes; user UUIDs only).
- Config is env-only (`config.rs`); add every new variable to `.env.example`.
- Tests drive the real HTTP router (`tower::ServiceExt::oneshot`) from `apps/api/tests`. Each new endpoint ships a happy-path test, a not-logged-in test and a wrong-User test.
- Migrations must work with the previous release still running (expand, then contract).
- Build and test with `--locked`; `cargo fmt`, `cargo clippy -- -D warnings`, `cargo deny check` must pass.

## Contract

- Never hand-edit generated files (`openapi.json`, `packages/contract/src/generated/`). The hand-written ky glue is `packages/contract/src/ky-mutator.ts`.
- Any handler or type change that affects the API: run `cargo xtask contract` (needs pnpm; `pnpm install` once) and commit `openapi.json` and the generated TS together with the change. CI regenerates and fails on a diff.
- Every handler carries one `#[utoipa::path]` and is registered in `router::routes`; every operation has a doc comment (description), a description on every response, and an explicit `Problem` `$ref` (`application/problem+json`) for errors. `tests/contract.rs` enforces this.
- Wire rules: UUID v7 string ids, RFC 3339 UTC timestamps, no JSON number above 2^53, errors are `Problem` bodies with a stable `code` and `request_id`.
- Generated functions return `{ data, status, headers }` for every response, including errors: check `status` before using `data`.
- The spec is built with no DB or network (`emit-spec` bin) and is not served in production.
