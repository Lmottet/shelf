# shelf

Track the books you own, want and read, in shared Libraries. A Rust API with a web app and an Android app.

| Folder              | What                                                 | Docs                                 |
| ------------------- | ---------------------------------------------------- | ------------------------------------ |
| `apps/api`          | Rust API (axum, sqlx, Postgres)                      | `AGENTS.md`                          |
| `apps/web`          | Web app for Users and Admins (Vite, React, TanStack) | `AGENTS.md`, "Web app"               |
| `apps/mobile`       | Android app (Expo)                                   | `apps/mobile/README.md`              |
| `packages/contract` | TypeScript client generated from the API's OpenAPI   | `AGENTS.md`, "Contract"              |
| `packages/shared`   | Platform-neutral TypeScript for both apps            | `docs/adr/0002-…`                    |
| `infra`             | Deploys, backups, one-time setup                     | `infra/SETUP.md`, `infra/BACKUPS.md` |

Vocabulary: `GLOSSARY.md`. Decisions: `docs/adr/`.

## Quick start

Needs Rust (pinned by `rust-toolchain.toml`), Node (`.nvmrc`), pnpm (`packageManager` in `package.json`) and Postgres 18.

```sh
pnpm install
cp .env.example .env              # then point DATABASE_URL at your Postgres
docker compose up -d db           # or any local Postgres 18
(cd apps/api && cargo sqlx migrate run)
cargo run -p shelf-api --bin server

cp apps/web/.env.example apps/web/.env.local
pnpm --filter @shelf/web dev      # http://localhost:5173
```

## Checks

```sh
pnpm check                        # formatting, then lint, type-check and tests in every TS package
cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo nextest run --workspace --locked   # cargo-nextest: https://nexte.st
```

CI runs the same, plus the generated-files checks and a lint of the workflows, behind one required `ci-ok` job. On a pull request it skips the areas the change does not touch.
