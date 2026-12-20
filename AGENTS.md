# AGENTS.md

Vocabulary: `GLOSSARY.md`. Decisions: GitHub issue #1 (spec) and its sub-issues. Workflow: trunk-based, short branches, squash merge to `main`, `ci-ok` required.

## Folder map

- `apps/api/` Rust crate `shelf-api` (axum, lib + `server` bin). `apps/web/`, `apps/mobile/` reserved, empty.
- `packages/contract/` TS contract package `@shelf/contract` (added by the contract-pipeline ticket).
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

Added with the contract-pipeline ticket: never hand-edit generated files; regenerate with `cargo xtask contract` and commit `openapi.json` and the generated TS together with any handler or type change.
