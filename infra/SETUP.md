# Production setup (Render + Neon + ghcr.io)

Placeholders only. Real values live in the Render dashboard and GitHub secrets, never in this repo.

## Pipeline

1. Merge to `main`; the `CI` workflow runs.
2. `Deploy` (`.github/workflows/deploy.yml`) runs when CI succeeds: builds the image, pushes `ghcr.io/<owner>/shelf-api:<sha>` and `:latest`, migrates Neon over the **direct** URL, calls the Render deploy hook with that image, then polls `/healthz` until it reports the new SHA.
3. A failing migration stops the job before the hook, so the previous version keeps serving.

## One-time setup

### Neon
- Project `shelf`, region AWS Europe Central 1 (Frankfurt), Free plan, branch `production`.
- Postgres major version: **18** (default at creation, 2026-12-20). Re-check if Neon changes the default.
- Two URLs from the project's Connect dialog: **direct** (for migrations) and **pooled** (for the API at runtime; decide after the `connect_lazy`/`statement_timeout` check from the spec).

### GitHub (`<owner>/shelf`)
- Actions secrets: `NEON_DIRECT_URL` (direct connection string), `RENDER_DEPLOY_HOOK` (the service's deploy hook URL, which already contains a `?key=`).
- Actions variable: `API_BASE_URL` (e.g. `https://api.<your-domain>`, no trailing slash).
- After the first push, set the `shelf-api` package on ghcr.io to **public** so Render can pull it without a registry credential (the repo is public and the image holds no secrets).

### Render
- Retire any pre-existing free web service first (only one fits the free hours budget).
- New > Blueprint > this repo; it reads `render.yaml`. Every `sync: false` variable is left empty by the Blueprint: fill them in the dashboard (see `.env.example` for names).
- Copy the service's Deploy Hook into the `RENDER_DEPLOY_HOOK` secret.

### Domain and uptime
- `api.<your-domain>` CNAME to the Render hostname, **DNS only** (no proxy), then add it as a custom domain in Render.
- Uptime ping on `https://api.<your-domain>/healthz` every 5 minutes (keeps the free instance warm).

## Rollback

Actions > **Rollback** > Run workflow with the 40-character SHA of an older commit. It redeploys the already-published image (no rebuild, no migration) and waits for `/healthz` to report that SHA. Only SHAs that passed through `Deploy` have an image.

## Checks to record after the first real deploy

- [ ] Render sets `X-Forwarded-For` as expected (one test request; used by rate limiting).
- [ ] Neon's Postgres major matches CI/local Postgres.
- [ ] Image size and memory use fit the free instance.
- [ ] A deliberately failing migration leaves the old version serving.
- [ ] Rollback to an older SHA works without a rebuild.

Results go here, with the date:

| Check | Result | Date |
|---|---|---|
| | | |
