# Postgres and API tests

## A Postgres server

Local Postgres 19 (matches Neon), role/password/db `shelf`: `docker compose up -d db` (port 5432), or on a machine without Docker a portable Postgres 19 cluster (`initdb -D <dir> -U shelf`, `pg_ctl -D <dir> -o "-p 5433" start`, then once `createdb -p 5433 -U shelf shelf`). `.env` holds the `DATABASE_URL` that matches the machine; read it before assuming a port. The pool is lazy; the app and `/healthz` work with Postgres down.

## Writing SQL on a branch

Create a throwaway database on the same server (`shelf_<branch>`), point `DATABASE_URL` at it with `SQLX_OFFLINE` unset, `cargo sqlx migrate run` from `apps/api`, and drop it when done (drop and recreate it after renumbering a migration).

## Writing API tests

- Tests drive the real HTTP router (`tower::ServiceExt::oneshot`) from `apps/api/tests/api`: one binary, one file per module (a folder once it grows), `support` for the harness.
- `support::send` holds every answer to the contract, and fails on a method and path the contract does not have; what is deliberately outside it (test-only routes, preflights, unknown routes) goes through `send_unchecked`.
- `#[sqlx::test(migrator = "shelf_api::db::MIGRATOR")]` gives a fresh database per test; `TestApp::new(pool)` (in `tests/api/support`) gives the Router, pool, `Clock` (adjustable) and a wiremock `mock` server whose URL fills `config`'s external base URLs.
- `TestApp::new` uses generous limiters; `TestApp::strict` restores the real auth limiter.
- `FakeGoogle` (`tests/api/support/google.rs`) signs ID tokens with a throwaway RSA key kept in `tests/api/support/` (not a secret) and plays JWKS and the token endpoint, PKCE check included.
- `users(pool)` returns a `Users`: the app, the pool and the tokens of a signed-in Admin and two Users; `bearer_for` adds more.
- The `users` trigger blocks deleting or demoting an Admin; a manual SQL demote must disable it first.
- A test that a busy machine could fail (an upper bound on real time, or a short real timeout) is named `timing_…`, and `.config/nextest.toml` runs it alone. A lower bound, or waiting out a long timeout, needs no such name.
