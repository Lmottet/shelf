---
status: accepted
---

# $0 hosting: the API on Render, Postgres on Neon, the web app on Cloudflare

**Context**: About 10 to 50 Users and a few thousand books. Hosting and database must cost nothing;
a domain name is the only accepted spend. Cold starts are tolerable, and leaving a provider must
stay cheap.

**Decision**:

- **API**: one Render Free web service in Frankfurt, running a public image from ghcr.io
  (`render.yaml`). A merge to `main` builds `shelf-api:sha-<commit>`, migrates the database, calls
  the Render deploy hook with that image and waits for `/healthz` to report the commit. Rollback
  runs an older image; the database only rolls forward.
- **Database**: Neon Free in Frankfurt. Migrations run from CI over the direct connection, never at
  app startup. The API is meant to use the direct host too, with its own small pool (5 connections at
  most, opened on demand, closed after 4 idle minutes so Neon can suspend at 5), not Neon's pooler.
- **Web app and domain**: the web app as static assets on Cloudflare Workers, on the same
  registrable domain as `api.`, so the Session cookie is first-party. `deploy.yml` uploads it after
  the API release. The API record is DNS only, not proxied.
- **Staying awake** (a manual step in `infra/SETUP.md`): an uptime ping on `/healthz`, which never
  touches Postgres, so Render stays up while Neon is allowed to sleep.
- **Backups**: a nightly encrypted `pg_dump` from a small private repository (`infra/BACKUPS.md`).
- **Environments**: production only. A scrubbed local copy of production is where to try things
  against real data.
- **No Terraform**: the Neon project, the Render variables, DNS and the **GitHub settings** are set
  by hand. `infra/SETUP.md` covers the environment and secrets. `main` takes squash-merged pull
  requests only, up to date and green on `ci-ok`. Also on: private vulnerability reporting, CodeQL
  default setup, required SHA pinning for actions; Wiki and Projects are off. `render.yaml` describes the Render service.
- **Postgres 19**, not Neon's default 18: Neon has no in-place major upgrade, so moving later means a
  new project and a dump and restore.
- **Logs**: Render is the only sink. Errors also go to Sentry (ADR 0015).

**Rate limits**: in memory, one token bucket (`apps/api/src/ratelimit.rs`), refused with 429 and
`Retry-After`. State is lost on restart, which is accepted at this scale.

- Per client IP, every request except `/healthz`, `/healthz/bot` and CORS preflights: burst 50, then 10 a second.
- Sign-in and sign-out routes, per IP as well: burst 10, then one every 6 s.
- ISBN lookup and its confirm step, per User: burst 30, then one every 2 s.
- Discord Library commands, per User: 10 in any minute.

The client IP is `CF-Connecting-IP`, else the rightmost `X-Forwarded-For` entry, else the socket
peer. Render passes all web service traffic through Cloudflare, which sets that header from the
connection it received. Behind two proxies, the rightmost `X-Forwarded-For` entry may name a hop
many visitors share, and one of them could then use up everyone's limit. A leftmost entry is
whatever the client typed. A host without Cloudflare in front would let a client type
`CF-Connecting-IP` too: when leaving Render, drop it.

**Considered**:

- Koyeb Free and Cloud Run (both need a card), Fly.io and Cloudflare Containers (not free), Render's
  native Rust build (slow compiles against a build-minute cap).
- Supabase (pauses after a week idle; the fallback if Neon goes) and Render Postgres (free database
  expires after 30 days).
- Terraform for GitHub, Neon, Render and Cloudflare: its state would hold secrets and need another
  account, each deploy changes the image tag outside it, and it makes leaving no easier.
- `tower-governor` for the limits: our own bucket is small and one dependency fewer.

**Consequences**: A sleeping Render instance takes about a minute to wake. Neon adds a few hundred
milliseconds after a suspend. Settings changed by hand can drift from the runbook without anyone
noticing. The free instance hours cover only one Render service.
Free tiers change without notice, and Render does not document the deploy hook for an image on the
free plan: it works today, so if a deploy stops arriving, look there first.

**Exit**: plain Postgres (the nightly dump proves it), a standard image, configuration from the
environment only, and nothing provider-specific in the code. The image can go to Koyeb, Cloud Run or
Fly.io; the data to Supabase or paid Neon with `pg_restore`.

## How to evaluate this yourself

- Read each provider's own pricing and limits pages and their "last updated" stamps. Ask four
  questions of any free tier: does it sleep, what does a cold start cost, is a card required, can
  usage become a bill? Trust limits stated as numbers, "free" rather than "trial" wording and a
  stable history, and re-check before launch and whenever a tier changes.
- Do the arithmetic yourself. Neon: 0.25 CU × awake hours against 100 CU-hours a month, so awake all
  month (about 182) does not fit, hence a `/healthz` without a database. Render: 750 instance hours
  against about 730 in a month, hence one service. (Figures from December 2026.)
- Check the exit path: restore a dump into a local Postgres, and run the image with plain Docker.
- Client IP: from one address, send requests with a different forged `CF-Connecting-IP` and
  `X-Forwarded-For` each time and see that the limit still applies, then see that a second address
  is not refused while the first still is. `infra/CHECKS.md` records what was run; the `CF-Connecting-IP` check is still to run there. Never trust a forwarded header without knowing
  which hop sets it. The limiters are tested with small bursts in `apps/api/tests/api`.
