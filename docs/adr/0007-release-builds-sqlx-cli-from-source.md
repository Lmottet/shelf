---
status: accepted
---

# The release job builds `sqlx-cli` from source

**Context**: Before a Deploy, the release job applies the migrations with `sqlx-cli`, which gets the
direct database URL: full access to every User's data. `sqlx-cli` publishes no binaries, and
`taiki-e/install-action` has none for it: it falls back to `cargo-binstall` (its latest version),
which downloads a build made by a third party. #207 asked for that action everywhere, and #211
shipped it here too.

**Decision**: the release job compiles the pinned `sqlx-cli` from crates.io with `--locked`, on
every run that migrates. It keeps no copy in the Actions cache: a restored binary would not have
been built by the job that hands it the database URL. CI may still use prebuilt tools: its job holds
no secret.

**Why**: the program that holds the database URL comes from the `sqlx` authors' source. The risk it
removes is small, so the fix is too: it is what the job did before #211.

**Considered**:

- A `migrate` command in the API binary, run from the image being released. No tool to install, but
  new code and tests for a small risk.
- Keeping the prebuilt download. Fastest, but it trusts two more parties with the database.

**Consequences**: a release with migrations takes a few minutes longer. `sqlx-cli` is
written in `ci.yml` and `release.yml`; Renovate moves both, and it stays on the minor of `sqlx`.
