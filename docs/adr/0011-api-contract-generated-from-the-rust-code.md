---
status: accepted
---

# The API contract is generated from the Rust code, down to the TypeScript client

**Context**: A Rust API and two TypeScript apps must not drift apart, most of the code is written
with AI agents, and clunky code generation was a real worry.

**Decision**:

- utoipa and utoipa-axum build an OpenAPI 3.1 document from annotations on the handlers.
- `cargo xtask contract` writes `openapi.json` with no database or network, then Orval generates the
  client in `packages/contract` (`@shelf/contract`): types and one function per operation, sent
  through a small ky mutator written by hand. No zod, no query hooks.
- The spec and the generated code are committed, the generator is pinned exactly, and CI regenerates
  them and fails on a diff.
- Wire rules: UUID v7 string ids, RFC 3339 UTC timestamps, no number above 2^53, errors as RFC 9457
  `application/problem+json` with a stable `code` and `request_id`. A function returns
  `{ data, status, headers, request }`, errors included.
- The Google redirect and callback are browser navigations and stay outside the contract. The spec
  is not served in production.

**Why**: the Rust types are the only place the shape is written. Orval and Hey API both produced
correct, repeatable types in a trial; Orval won on churn: it was releasing regularly and had a clean
`npm audit`, while Hey API had shipped no stable release since June 2026.

**Considered**: Hey API (runner-up); ts-rs with a hand-written client (types only, so routes drift;
still the fallback); aide and specta (smaller or unstable); openapi-typescript (maintenance mode);
hand-written types (nothing catches drift).

**Consequences**: each handler carries a `#[utoipa::path]`, each response a description, and each
operation an explicit `Problem` reference; `tests/api/contract.rs` enforces it, and the test harness
holds real responses to the spec. Generated files live in git. We own the mutator. `AGENTS.md`
("Contract") has the working rules.

## How to evaluate this yourself

- Change a response field, run `cargo xtask contract`, and check that the diff and the TypeScript
  errors point where expected. Run it twice: the second run must change nothing.
- npm packages: `npm view <pkg> time --json` for the date of the last **stable** release, not just
  its number; `npm audit` in a throwaway install; compare the last commit on main with the last
  release, since a fix that never ships is a warning sign.
- The trial did not cover React Native, so try the client on a real device after bumping Orval or ky.
- Crates: as in ADR 0008.
