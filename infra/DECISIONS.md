# Decisions and how to evaluate them yourself

One short note per major decision: what was chosen, what it was weighed against, and how to re-check it without trusting this file. The spec and the full reasoning live in GitHub issue #1 and its sub-issues. Re-run these checks before launch and whenever a dependency or free tier changes.

Generic checks for any crate: its crates.io page (release cadence, yanks, owners, recent downloads), docs.rs (build status, examples), the repo (last commit, issue triage, MSRV), `rustsec.org/packages/<name>.html`, and `cargo deny check` in this repo (CI runs it on every PR and weekly via `advisories.yml`).

## axum and sqlx

- Chosen: axum (tower middleware, extractors that make default-deny auth easy) and sqlx with compile-time checked `query!`/`query_as!` and plain SQL migrations. Alternatives: actix-web, Diesel, SeaORM.
- Evaluate: crates.io and docs.rs pages above, `lib.rs/axum` reverse dependencies, and a one-hour throwaway crate with one migration and one `query_as!`; rename a column and read the compile error. Try the alternatives the same way. Offline builds depend on the committed `.sqlx/`; `cargo sqlx prepare --workspace --check` proves it is current.

## Google sign-in: jsonwebtoken plus a cached JWKS (not openidconnect)

- Chosen: verify Google ID tokens with `jsonwebtoken` and a cached JWKS (`apps/api/src/auth/google.rs`), for both the web callback and `POST /auth/google/mobile`. Deviation from the original plan, which named `openidconnect`: a mobile ID token is minted by the native app, not by a login this server started, and needs no discovery round trip. Cost: more of our own code (PKCE, `state`, `nonce`, `email_verified`) which tests cover with a fake Google (`apps/api/tests/api/support/google.rs`).
- Evaluate: walk Google's "Verify the Google ID token" checklist (signature, `aud`, `iss`, `exp`) and RFC 9700 against the code; the tests reject a wrong `aud`, an expired token and a bad signature. Compare with `openidconnect` (`examples/google.rs`; single long-running maintainer, so check open issues and last commit).

## ISBN providers: Open Library, then Google Books

- Chosen: shared Edition table, then Open Library (free, no key, saved straight into the shared Edition), then Google Books (keyed; a hit is held only in a short in-memory cache and saved when the User confirms, per the API terms), then manual entry. A miss table avoids repeat calls. Outbound calls are spaced per provider and the overall lookup has a deadline.
- Evaluate: probe `https://openlibrary.org/isbn/<isbn>.json` and the Google Books `volumes?q=isbn:<isbn>` endpoint with a few ISBNs you own and compare coverage, speed and cover quality. Read each provider's current terms and quotas (Open Library asks for a contact email in the User-Agent; Google Books needs `GOOGLE_BOOKS_API_KEY` and restricts caching).

## Render and Neon free tiers

- Chosen: Render free web service running a prebuilt image from ghcr.io, and Neon free Postgres (Frankfurt). Both free, with cold starts accepted; an uptime ping on `/healthz` keeps the instance warm. Setup is in `infra/SETUP.md`.
- Evaluate: read each provider's own pricing and limits pages and their "last updated" stamps; ask four questions of any free tier (does it sleep, what is a cold start, is a card required, can usage become a bill). Do the quota arithmetic yourself (Neon: 0.25 CU x awake hours against 100 CU-hours a month). Check the exit path: `pg_dump` for the database, a plain Docker image for the service. Render does not document the prebuilt-image deploy hook for the free plan, so re-run the spike (deploy a trivial image via the hook) before launch.

## Rate limits

- Chosen, all in memory (reset on restart, accepted at this scale), one token bucket in `apps/api/src/auth/ratelimit.rs`, 429 problem with `Retry-After`:
  - global per client IP: burst 50, then 10 requests per second, every route except `/healthz`;
  - `/auth/*` per IP: burst 10, then one every 6 s;
  - ISBN lookup per User: burst 30, then one every 2 s.
  The client IP is the rightmost `X-Forwarded-For` entry (the hop our own proxy appended), else the socket peer.
- Evaluate: confirm Render appends to `X-Forwarded-For` as assumed (one request with a forged leftmost entry, see the checklist in `infra/SETUP.md`); never trust a forwarded-IP header without knowing which hop adds it. The tests in `apps/api/tests/api.rs` and `auth.rs` exercise the limiters with small bursts. Alternative: `tower-governor` (more features, another dependency).

## Contract pipeline (utoipa, OpenAPI, orval-style generated TypeScript)

- Chosen: handlers carry `#[utoipa::path]`, `cargo xtask contract` emits `openapi.json` with no DB or network and generates the TypeScript client in `packages/contract`; CI regenerates and fails on any diff. A thin hand-written ky mutator keeps the generated code usable on web and mobile.
- Evaluate: `npm view <pkg> time --json` for the date of the last stable release (not just the version), `npm audit` in a throwaway install, and the repo's latest commits; "last commit on main" far ahead of "last release" is a maintenance signal. Alternatives considered: Hey API, Orval, ts-rs with hand-written ky. Check the generator's React Native behaviour on a device, which research did not verify.
