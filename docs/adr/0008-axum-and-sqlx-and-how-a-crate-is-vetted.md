---
status: accepted
---

# The API is axum and sqlx, and every crate is vetted the same way

**Context**: The API had to be written in Rust by someone new to Rust, largely with AI agents, so
the tools needed large ecosystems, stable public material and errors that show up at compile time.

**Decision**:

- Web framework: **axum**, with tower and tower-http for middleware.
- Database: **sqlx** over Postgres, no ORM. Queries use `query!`/`query_as!`, checked at compile
  time against the committed `.sqlx/` cache, and migrations are plain SQL.
- Supply chain: `Cargo.lock` is committed and builds use `--locked`. `cargo deny` (advisories,
  licenses, bans, sources) runs on pull requests, and a weekly workflow (`advisories.yml`) checks
  advisories again. Renovate waits 7 days before offering a new release. A 0.x crate's minor bump
  (axum, sqlx) is made by hand.

**Why**: axum's extractors and tower's layers make "closed by default" routes easy to build, and it
was by far the most used framework when it was chosen. sqlx gives compile-time safety without an
ORM's second model of the schema. Change tracking and lazy loading translate badly to Rust, and the
aggregate queries would be raw SQL anyway.

**Considered**:

- actix-web: mature and fast, but with its own middleware system instead of tower's.
- SeaORM: the runner-up. It sits on sqlx, so adding it later stays possible.
- Diesel: typed query builder, but sync first, and `libpq` is friction on Windows.
- Rocket, Poem, Salvo, warp, Loco: weaker fits.

**Consequences**: CRUD is written by hand. Both crates are 0.x, so a minor release can break and is
planned work. Developing needs a local Postgres, and `.sqlx/` has to be regenerated after a query or
migration changes (CI checks it).

## How to evaluate this yourself

For any crate: its crates.io page (release cadence, yanks, owners, recent downloads), docs.rs (build
status, examples), the repository (last commit, issue triage, `rust-version`, the unreleased section
of the changelog), `rustsec.org/packages/<name>.html`, and `cargo deny check` here. `lib.rs/<name>`
shows who depends on it. An advisory does not disqualify a crate: look at its date, severity and how
fast it was patched. Re-run these checks before launch and whenever a dependency changes.

For this choice: build a one-hour throwaway crate with one migration and one `query_as!`, rename a
column and read the compile error, then try SeaORM or Diesel the same way.
`cargo sqlx prepare --workspace --check` proves the committed cache is current.
