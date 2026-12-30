# shelf

[![Deploy](https://github.com/Lmottet/shelf/actions/workflows/deploy.yml/badge.svg?branch=main)](https://github.com/Lmottet/shelf/actions/workflows/deploy.yml)
[![CI (nightly)](https://github.com/Lmottet/shelf/actions/workflows/ci.yml/badge.svg?branch=main&event=schedule)](https://github.com/Lmottet/shelf/actions/workflows/ci.yml?query=event%3Aschedule)
[![License](https://img.shields.io/github/license/Lmottet/shelf)](LICENSE)
[![Rust](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FLmottet%2Fshelf%2Fmain%2Frust-toolchain.toml&query=%24.toolchain.channel&label=Rust)](rust-toolchain.toml)
[![axum](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FLmottet%2Fshelf%2Fmain%2Fapps%2Fapi%2FCargo.toml&query=%24.dependencies.axum&label=axum)](apps/api/Cargo.toml)
[![React](https://img.shields.io/github/package-json/dependency-version/Lmottet/shelf/react?filename=apps%2Fweb%2Fpackage.json&label=React)](apps/web/package.json)
[![Expo](https://img.shields.io/github/package-json/dependency-version/Lmottet/shelf/expo?filename=apps%2Fmobile%2Fpackage.json&label=Expo)](apps/mobile/package.json)

Shelf is the technical name of **Hexbound**: track the books you own, want and read, in shared Libraries. A Rust API with a web app and an Android app.

| Folder              | What                                                 | Docs                                                         |
| ------------------- | ---------------------------------------------------- | ------------------------------------------------------------ |
| `apps/api`          | Rust API (axum, sqlx, Postgres)                      | `AGENTS.md`                                                  |
| `apps/web`          | Web app for Users and Admins (Vite, React, TanStack) | `apps/web/AGENTS.md`                                         |
| `apps/mobile`       | Android app (Expo)                                   | `apps/mobile/README.md`                                      |
| `packages/contract` | TypeScript client generated from the API's OpenAPI   | `AGENTS.md`, "Contract"                                      |
| `packages/shared`   | Platform-neutral TypeScript for both apps            | `docs/adr/0002-one-web-app-and-shared-package.md`            |
| `infra`             | Deploys, backups, one-time setup                     | `infra/SETUP.md`, `infra/BACKUPS.md`, `infra/POST-DEPLOY.md` |

Vocabulary: `GLOSSARY.md`. Decisions: `docs/adr/`.

## Prerequisites

Commands below are for a POSIX shell (Git Bash on Windows).

- **Rust**: install [rustup](https://rustup.rs). It installs the toolchain `rust-toolchain.toml` pins on the first `cargo` call. The build also needs a C compiler (on Windows, the Visual Studio C++ build tools that rustup offers to install).
- **Node**: the version in [`.nvmrc`](.nvmrc), from [nodejs.org](https://nodejs.org) or a version manager. `pnpm install` refuses any other major.
- **pnpm**: `npm install --global pnpm`. Inside the repo it switches itself to the version `packageManager` pins in `package.json`.
- **Postgres 19**: [Docker](https://docs.docker.com/get-started/get-docker/) with `docker-compose.yml`, or your own server. For your own, create a `shelf` role (password `shelf`, as in `.env.example`) that may create databases, since each test makes one, and a `shelf` database. As a superuser: `createuser --createdb --pwprompt shelf && createdb --owner shelf shelf`.
- **sqlx-cli** (migrations and the query cache), at the version releases use, and **[cargo-nextest](https://nexte.st)** (test runner):

```sh
cargo install sqlx-cli --locked --no-default-features --features rustls,postgres \
  --version "$(sed -n 's/.*SQLX_CLI_VERSION: *//p' .github/workflows/release.yml)"
cargo install cargo-nextest --locked
```

## Quick start

```sh
pnpm install
cp .env.example .env              # then point DATABASE_URL at your Postgres
docker compose up -d --wait db    # skip with your own Postgres
node scripts/dev-db.mjs           # applies the migrations of origin/main
cargo run -p shelf-api --bin server

# in a second terminal
cp apps/web/.env.example apps/web/.env.local
pnpm --filter @shelf/web dev      # http://localhost:5173
```

Claude Code runs `scripts/dev-db.mjs` when a session starts, so the dev database follows `origin/main`; on a branch with its own migrations, see `AGENTS.md`, "Database". The API starts with the placeholders in `.env`; Google sign-in and the Google Books fallback need real values (`infra/SETUP.md`, "Google Cloud"). The Android app has its own setup: `apps/mobile/README.md`.

## Checks

These are for a person checking the whole repo; agents follow `AGENTS.md`, "Local checks and CI". Rust tests need the Postgres server above.

```sh
pnpm check                        # formatting, then lint, type-check and tests in every TS package
cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo nextest run --workspace --locked
```

After changing an API handler or type, regenerate the contract and commit `openapi.json` and `packages/contract` with the change:

```sh
cargo xtask contract
```

CI (`.github/workflows/ci.yml`) is the full list of checks, behind one required `ci-ok` job. On a pull request it skips the areas the change does not touch.
