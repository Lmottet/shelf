# Migrations

The rules every migration follows are in `AGENTS.md`, "Migrations". This is the detail behind them.

- "Works with the previous release" is more than "same columns": a new value the previous binary decodes into an enum (a text enum column, a view's CASE) makes it answer 500. Ship the enum variant one release before any SQL can produce it. A column the previous release writes is dropped two releases later: first a release that stops writing it (the column keeps a default), then the drop.
- The order of versions is checked by `infra/check-migration-order.mjs`, run by CI. The newest may be dated ahead of today, so check `ls apps/api/migrations`. sqlx checks each merged migration's checksum.
- CI lints new migrations with squawk (`.squawk.toml`) and refuses a change to a merged one.
- A migration that moves data gets a test that seeds the previous schema: `#[sqlx::test(migrations = false)]` with `support::migrations::{before, rest}` (example in `tests/api/libraries.rs`).
- On a pull request that changes migrations (or `ci.yml`), CI's `previous-release` job runs the base commit's API tests against them. It covers what those tests do with data the old code writes: a renamed, dropped or newly required column, say. It does not cover a new enum value no old test makes the new SQL produce, anything the old tests never call, locks under live traffic, or old web and mobile clients. A test that inventories the schema (`prod_copy`) says nothing about the running release and is excluded there. A red job can also be an old test that no longer holds although production would be fine. The base stands for the release running: the release asks `/healthz` and warns, without stopping, when another commit is running and migrations were added since it.

## Existing rows

- Ask what every row written before the change holds, and what the new code does with it. The pull request says the answer.
- A backfill runs in a migration, can be run again without harm, and reads nothing from outside the database. One that can't (it calls a lookup, or takes long enough to hold up a release) is planned with the maintainer.
- A constraint the old rows may break: find out what they hold before writing it. Add it `NOT VALID`, fix the rows, and `VALIDATE` it in a later migration.
- Anything that deletes or rewrites what a member recorded (a dropped column, deleted rows, a lossy type change) needs the maintainer's go-ahead. The nightly backup (`infra/BACKUPS.md`) is the way back, and it loses what was written since.
- Don't read production data to find out; ask the maintainer, or have them run the query.
