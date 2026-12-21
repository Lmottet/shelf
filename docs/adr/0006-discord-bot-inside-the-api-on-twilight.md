---
status: accepted
---

# The Discord bot runs inside the API process, built on twilight

**Context**: Shelf gets one Discord bot with slash commands, reactions to ordinary messages and timed
posts. Reactions need a permanent gateway connection. Hosting must stay at $0: one always-on Render
Free service already uses about 744 of the 750 free hours, and background workers have no free plan.
`deny.toml` refuses crates with open advisories and git dependencies.

**Decision**: The bot is a task inside the `shelf-api` process, in a `discord` module of that crate.
It reaches the domain by calling the same Rust functions as the HTTP handlers, so the Library
visibility gate stays in one place. It is built on twilight, with `twilight-interactions` for slash
commands.

**Why**: A second service does not fit the free hours. twilight was the only library compared that is
both released on crates.io and passes `cargo deny check` in this workspace.

## Considered Options

- **serenity 0.12 with poise.** A better developer experience, with a command framework. Rejected:
  7 RustSec advisories in the TLS crates it pins, which we would have to ignore for the whole
  workspace.
- **serenity `next` with poise.** Rejected: unreleased, git only.
- **HTTP interactions only, no gateway.** Rejected: the bot could not react to ordinary messages.
- **A separate service or background worker.** Rejected: not free.

## Consequences

- Command and button dispatch is our own code.
- The bot shares the API's memory and CPU (512 MB, 0.1 CPU, not yet measured). A bot failure must
  leave the API serving.
- Every deploy connects two bots for at least 60 seconds, so replies must tolerate duplicates.
- The keep-warm ping becomes a requirement: if the service sleeps, the bot is offline.
- The choice of library is worth revisiting if serenity releases its `next` branch. The choice to
  stay in one process is not, while hosting is Render Free.
