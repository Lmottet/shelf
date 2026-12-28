# Production setup (Render + Neon + ghcr.io)

Placeholders only. Real values live in the Render dashboard and GitHub secrets, never in this repo.

Once deployed, and after any sign-in or provider change, run [`POST-DEPLOY.md`](POST-DEPLOY.md).

## Pipeline

1. A push to `main` starts `Deploy` (`.github/workflows/deploy.yml`), which first calls `ci.yml`. A pull request that touches the API also lints the `Dockerfile`, builds the image and smoke-runs it, without pushing.
2. When CI passes it builds the image and pushes `ghcr.io/<owner>/shelf-api:sha-<commit>`, then calls `release.yml`, which tries the pending migrations on a Neon branch (see "Trying migrations first"), migrates Neon over the **direct** URL, calls the Render deploy hook with that image, then polls `/healthz` until it reports the new SHA, then points `:latest` at that image. After that, `deploy.yml` builds the web app and uploads it to Cloudflare (see "Web app").
3. A failing migration stops the job before the hook, so the previous version keeps serving.
4. `Rollback` calls the same `release.yml` without migrating, so `:latest` moves to the rolled-back image. Deploy passes it `NEON_DIRECT_URL`, `NEON_API_KEY` and `RENDER_DEPLOY_HOOK` by name, Rollback only the hook. The wait on `/healthz` gives up after 10 minutes.
5. Both release through the `production` lock, so only one of them migrates or calls Render at a time. That is all it does: it does not stop a later Deploy from releasing over a Rollback, and it keeps only one run waiting (see "Rollback").

`:latest` exists only because `render.yaml` must name an image that exists when the Blueprint is created or synced. Releases always name the commit. `:latest` moves only as the last step of a release, inside the lock, so it names the last image that was released and answered `/healthz`. If only that step fails, the run is red although the release is live: re-run the failed job, unless a newer release has run since.

## One-time setup

### Neon

- Project `shelf`, region AWS Europe Central 1 (Frankfurt), Free plan, branch `production`.
- Postgres major version: **19**, picked at creation: Neon still defaults to 18. Chosen on 2026-12-26 over staying on 18, which nobody had picked: Neon has no in-place major upgrade, so moving means a new project and a dump and restore, cheap before people join and harder after. 19's headline features are for bigger databases; the risk taken is a young `.0` release.
- One URL from the project's Connect dialog: the **direct** one, used both for migrations and by the API at runtime (ADR 0009): the API keeps its own small pool, so not the pooled one.

### GitHub (`<owner>/shelf`)

- Environment `production` (Settings > Environments), limited to the `main` branch, holding the variable `SENTRY_WEB_DSN` and the secrets `SENTRY_AUTH_TOKEN` (both under "Web app"), `NEON_DIRECT_URL` (direct connection string), `NEON_API_KEY` (see "Trying migrations first"), `RENDER_DEPLOY_HOOK` (the service's deploy hook URL, which already contains a `?key=`), `CLOUDFLARE_API_TOKEN` (see "Web app").
- Actions variables: `API_BASE_URL` (e.g. `https://api.<your-domain>`, no trailing slash) `NEON_PROJECT_ID` (Neon > Project settings) and `CLOUDFLARE_ACCOUNT_ID`.
- After the first push, set the `shelf-api` package on ghcr.io to **public** so Render can pull it without a registry credential (the repo is public and the image holds no secrets).

### Trying migrations first

When a release has migrations that production has not applied, `infra/try-migrations.mjs` runs them on a temporary branch of production before the real run. With none pending it makes no Neon call.

- The branch is named `deploy-check-<run>-<attempt>`, is a copy of the branch whose compute `NEON_DIRECT_URL` names, has a 0.25 CU compute and is deleted afterwards. It also expires after an hour; where Neon refuses an expiry, the run warns and creates it without one.
- The migrations get **60 s** on the branch. It has no traffic, so this says nothing about lock waits.
- It fails closed: no branch (Neon down, branch or compute limit reached), a failed migration or one over the limit stops the deploy, and the previous version keeps serving. An estimated 0.02 CU-hours per deploy with a migration, out of 100 a month on Free.
- **The key:** Neon > organization settings > API keys, **project-scoped** to `shelf` (only an organization admin can create one). It cannot delete the project but can change everything in it, `production` included. It lives only in the `production` environment. To rotate it, create the new key, replace the secret, then revoke the old one.

**When the check fails:**

- "could not create the branch": the message is Neon's. At the branch limit, delete leftover `deploy-check-*` branches, then re-run the job.
- "DATABASE_URL's host is no compute of project …": `NEON_DIRECT_URL` and `NEON_PROJECT_ID` must belong to the same Neon project.
- "Could not connect to the branch": the new compute never answered. Re-run the job; if it persists, check Neon's status.
- "Migration N failed on the branch": the database's message is left out of the log, because it can quote a row and the log is public. To read it, create a branch of `production` in the Neon console, run `DATABASE_URL='<its direct URL>' sqlx migrate run --source apps/api/migrations` from the released commit, then delete the branch. A migration that failed here never reached production, so the fix is to change it, which the CI `Migrations` job refuses for a merged file: that pull request needs a maintainer's decision.
- "took more than 60 s": split the migration or batch its data change.
- "Delete branch … by hand": do so in the console; it holds a copy of production.

### GitHub security and features (human step)

Set by hand, not by code (ADR 0009). Compare with this list to spot drift:

- Settings > Advanced Security: **private vulnerability reporting** on (`SECURITY.md` sends reports there).
- Settings > Advanced Security: **CodeQL default setup** on, for Actions, JavaScript/TypeScript and Rust.
- Settings > Actions > General: **require actions to be pinned to a full-length commit SHA**.
- Settings > General > Features: **Wikis** and **Projects** off.

### Branch protection (human step, Settings > Rules / Branches)

- Repo Settings > General > Pull Requests: allow **squash merging only**; disable merge commits and rebase merging.
- Protect `main` with a ruleset: require a pull request, require status check **`ci-ok`** (the aggregate job of `ci.yml`; run CI once on a PR so GitHub lists it), require branches to be up to date, block force pushes and deletion.
- Do not require the individual jobs (Rust, Contract, Supply chain): `ci-ok` covers them, so jobs can be renamed without touching the rule.
- Settings > Actions > General: default workflow token permissions **read**; version updates come from Renovate (`.github/renovate.json5`), not Dependabot. Keep Dependabot **alerts** on.
- Install the [Renovate GitHub App](https://github.com/apps/renovate) on the repository (merge its onboarding pull request if it opens one). Its "Dependency Dashboard" issue should list `rust-toolchain.toml`, the Dockerfile images, `docker-compose.yml`, the CI Postgres service, `.nvmrc`, `engines.node`, `packageManager` and the tool versions in the workflows.

### Render

- Retire any pre-existing free web service first (only one fits the free hours budget).
- Setting up from scratch only: the Blueprint needs `:latest` before any release can create it. Let one `Deploy` build the image (its release fails while the hook secret is missing), then, logged in to ghcr.io with a token that can write packages, run `docker buildx imagetools create --tag ghcr.io/<owner>/shelf-api:latest ghcr.io/<owner>/shelf-api:sha-<commit>`.
- New > Blueprint > this repo; it reads `render.yaml`. Every `sync: false` variable is left empty by the Blueprint: fill them in the dashboard (see `.env.example` for names), except those set later by their own section: the five R2 ones ("Cloudflare R2"), `EXPO_ACCESS_TOKEN` ("Push notifications", last), `DISCORD_BOT_TOKEN` ("Discord") and `SENTRY_DSN` ("Error reports").
- Copy the service's Deploy Hook into the `RENDER_DEPLOY_HOOK` secret of the `production` Environment.

### Google Cloud (sign-in and Books)

Until this is done, put any non-empty placeholder in the four Google variables: the API starts, but Google sign-in and the Google Books fallback fail.

1. In the Google Cloud console, create a project (e.g. `shelf`).
2. **Google Auth Platform** > Get started (the OAuth consent screen): app name `Hexbound` (what people signing in read; the project itself is named `shelf`), your support email, audience **External**. Under Data access the app needs only `openid`, `email` and `profile`, which are not sensitive scopes, so Google does not review the app.
3. **Audience**: while the app is in **Testing**, only the listed test users can sign in. Add yourself, then **Publish app** before inviting other Users.
4. **Clients** > Create client > **Web application**:
   - Authorized redirect URI: `<PUBLIC_API_URL>/auth/google/callback`. Add one per address the API answers on (the `onrender.com` one and, later, `https://api.<your-domain>`). Google requires an exact match.
   - No JavaScript origins are needed: the browser never talks to Google directly.
   - Copy the client ID into both `GOOGLE_CLIENT_ID` and `GOOGLE_MOBILE_AUD`, and the secret into `GOOGLE_CLIENT_SECRET` (Render > Environment). The secret is shown in full only once.
5. **APIs & Services** > Library > enable the **Books API**. Then Credentials > Create credentials > API key, restricted to the Books API (API restrictions). Leave application restrictions off: Render's outbound IPs are not fixed. Store it as `GOOGLE_BOOKS_API_KEY`.
6. Save on Render and deploy, then sign in once: the first login with an address listed in `ADMIN_EMAILS` becomes an Admin.

7. Android clients, one per mobile app variant, each in its own project (**Development** below says why). A client is one package name plus one signing-key SHA-1; a build whose pair matches no client gets `DEVELOPER_ERROR` from the picker. The app still requests its ID token with the **web** client ID (`EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID`), so the token's `aud` is `GOOGLE_MOBILE_AUD` and the Android client IDs are copied nowhere.
   - **Development** (local builds of `apps/mobile`): in a **second project** (e.g. `shelf-dev`), never the production one. The development build is signed with a public key, so anyone can sign an app with it; a client for that key in the production project could let such an app get ID tokens the production API accepts. In `shelf-dev`:
     - Do steps 2 and 3, but leave the app in **Testing** with yourself as a test user.
     - Create a **Web application** client with the redirect URI `http://localhost:8080/auth/google/callback`. Put its ID in `GOOGLE_CLIENT_ID` and `GOOGLE_MOBILE_AUD` and its secret in `GOOGLE_CLIENT_SECRET` in your local `.env`, and its ID in `EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID` in `apps/mobile/.env`. A development build therefore cannot sign in against the production API.
     - Create an **Android** client: package `dev.lmottet.shelf.dev`, with the SHA-1 of the debug keystore that `expo prebuild` writes to `apps/mobile/android/app/debug.keystore` (React Native's public template key, not `~/.android/debug.keystore`). Read it after a prebuild, in PowerShell:
       `& "$env:JAVA_HOME\bin\keytool" -list -v -keystore apps\mobile\android\app\debug.keystore -alias androiddebugkey -storepass android -keypass android`
       (or `./gradlew signingReport` in `apps/mobile/android`). Expected today: `5E:8F:16:06:2E:A3:CD:2C:4A:0D:54:78:76:BA:A6:F3:8C:AB:F6:25`.
   - **Production** (`dev.lmottet.shelf`, EAS release key, in the production project): see "Google Cloud: production Android client" below.

No iOS client: the app is Android only for now.

8. **Privacy policy**, before publishing the app:
   - Cloudflare > the domain > **Email** > **Email Routing**: route `privacy@<your-domain>` to the Admins' mailbox and send it a test message. The web app's `/privacy` page shows this address.
   - **Google Auth Platform** > **Branding**: set the privacy policy link to `https://<your-domain>/privacy`, once that page is deployed.

### Google Cloud: production Android client (mobile release)

Google lets the production app (`dev.lmottet.shelf`) sign in only if a client in the project names that package and the SHA-1 of the key that signs it, which is the EAS release keystore. Do this once EAS holds that keystore (after the first production build, `apps/mobile/README.md`, "Releases"):

1. Read the SHA-1: in `apps/mobile`, run `eas credentials -p android` and pick the **production** profile. It lists the keystore with its **SHA1 Fingerprint**. (Not the debug keystore's: that one belongs to the development client.)
2. Google Cloud console, same project > **Google Auth Platform** > **Clients** > Create client > **Android**:
   - Name: `shelf-android-production`.
   - Package name: `dev.lmottet.shelf`.
   - SHA-1 certificate fingerprint: the value from step 1.
3. Nothing to copy out: the app never sends this client's ID. It asks for its ID token with the **web** client ID (`EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID` in `apps/mobile/eas.json`, the API's `GOOGLE_MOBILE_AUD`), and Google checks package plus SHA-1 against this client.
4. Install the production APK and sign in. A `DEVELOPER_ERROR` from Google sign-in means the package or SHA-1 does not match.

If the keystore ever changes (it must not, see `infra/BACKUPS.md`), add the new SHA-1 to this client.

### Error reports (Sentry)

The API reports every `error!` and panic to Sentry (ADR 0015), only when `SENTRY_DSN` is set. It goes in Render and nowhere else: never a developer machine or CI.

Done once (2026-12-27): the organization `lmottet` in the **EU** region, fixed from then on; the project `shelf-api`, with IP storage off, a `[Remove] [Anything] from [$user.geo.**]` data scrubbing rule, and one email alert on a new issue or a regression. The free plan takes 5,000 errors a month, then drops them.

By hand, once the release that reads it is deployed:

1. Copy the DSN from Sentry > `shelf-api` > Settings > Client Keys into `SENTRY_DSN` in Render > Environment (a Blueprint sync adds no `sync: false` value). Saving restarts the API.
2. Check the rest at the first error: see "Error reports" under "Checks to record".

The mobile app reports to the project `shelf-mobile`: its DSN is in `apps/mobile/eas.json`, and the upload token is an EAS environment variable (`apps/mobile/README.md`, "Source map token").

### Push notifications (Android)

The API sends pushes through the [Expo Push Service](https://docs.expo.dev/push-notifications/sending-notifications/). Push is on exactly when `EXPO_ACCESS_TOKEN` is set: unset, nothing is claimed or sent, so nothing in the code waits on this section. Phones also need the APK that carries `expo-notifications` (#105). Everything here is free.

Phones without Google Play services get no push.

1. **Firebase**: create a project on the **Spark** plan (no payment method), and add an **Android** app with package name `dev.lmottet.shelf`, and a second one `dev.lmottet.shelf.dev` for the development build. Download its `google-services.json`; #105 commits it and sets `android.googleServicesFile` in `apps/mobile/app.config.ts`.
2. **EAS project**: done, `EAS_PROJECT_ID` is set in `apps/mobile/app.config.ts`. The app needs it to get an Expo push token.
3. **FCM V1 key**: in Firebase, **Project settings > Service accounts > Generate new private key**. Upload it with `eas credentials` in `apps/mobile`: **Android > production > Google Service Account > Manage your Google Service Account Key for Push Notifications (FCM V1) > Set up > Upload a new service account key**. Then delete the local JSON file. It never goes into git.
4. **Access token**: on [expo.dev access tokens](https://expo.dev/settings/access-tokens), create a token and turn on **enhanced push security**, so only a caller with the token can push to the app. It is safe to do now; keep the token for step 6.
5. **Phones**: install the APK that carries `expo-notifications` (#105) and have everyone open it, signed in. A phone registers for push even while push is off.
6. **Render**, last: set `EXPO_ACCESS_TOKEN` on the API service. From then on, the announcements of upcoming Meetings that were never sent go out late. A push goes out once: as soon as one phone takes it, it is closed for everyone, and a phone that registers later never gets it. So set it only once the phones have registered.

Expo's terms, read on 2026-12-24: the service is free, up to 600 notifications a second per project and 100 messages per send request; `getReceipts` takes up to 1,000 ids, and receipts are cleared after 24 hours.

### Discord

The bot runs inside the API process (ADR 0006) and only when `DISCORD_BOT_TOKEN` is set. It needs two applications in the [Discord developer portal](https://discord.com/developers/applications): **production**, which reuses ninie's so the invited Guilds keep it, and **development**, for one private test Guild, so that development never answers in a real one.

For both applications:

1. **Installation**: set **Install Link** to **None** (Discord refuses to turn Public Bot off otherwise).
2. **Bot** > turn **Public Bot** off, so only you can add it to a Guild.
3. **Bot** > **Privileged Gateway Intents** > turn **Message Content Intent** on, **before** deploying: the bot asks for it, to read what Reactions answer, and without it Discord refuses the whole connection, slash commands included. Nothing else privileged.
4. Invite it to a Guild by opening `https://discord.com/oauth2/authorize?client_id=<application id>&scope=bot+applications.commands&permissions=274877992000`. The permissions are View Channel, Send Messages, Send Messages in Threads, Read Message History, Add Reactions and Embed Links.
5. **Bot** > **Reset Token** shows the token once.

Where the tokens go:

- **Production**: `DISCORD_BOT_TOKEN` in Render > Environment, and nowhere else. It never reaches a developer machine; if it does, reset it.
- **Development**: `DISCORD_BOT_TOKEN` in your gitignored `.env`.
- **CI** has none.

Once connected, the log says nothing about each Guild; they are listed at `/admin/discord`. A fatal refusal (a bad token, an intent not enabled) is logged as an error and the bot stays off until the next deploy, while the API keeps serving.

**Live since 2026-12-27** (#139), with ninie's content imported once. Never import it again.

**Memory:** the API logs its resident memory at startup and every hour (message `memory use`, field `resident_mib`, in Render > Logs). The startup line is written before the bot connects, so it is the baseline: after setting the token, compare the hourly lines with the free instance's 512 MB. Nothing is logged off Linux.

### Cloudflare R2 (Blog images)

Blog Post images are the one thing Shelf hosts (ADR 0005). Dashboard labels below follow Cloudflare's docs as of 2026-12-23. Until these steps are done the image endpoints answer 503 and everything else works.

Use **two buckets**: `shelf-blog` for production and `shelf-blog-dev` for local work, each with its own token. Do not point a local API at the production bucket: with a production copy (`infra/pull-prod.sh`) it has the real Post ids, so saving or deleting a Post locally would delete production images.

1. **R2 subscription:** R2 needs one on the Cloudflare account, added through a checkout in the dashboard (usage has a free tier).
2. **Buckets:** **R2 object storage** > **Create bucket**, once for each. Pick no **jurisdiction**: it cannot be changed afterwards, and a jurisdiction bucket answers only on its own endpoint (e.g. `<account-id>.eu.r2.cloudflarestorage.com`). A location hint (Western Europe, near Render in Frankfurt) is fine.
3. **Token**, once per bucket: **R2 object storage** > **Account Details** > **Manage** next to **API Tokens** > **Create Account API token** (it keeps working if the person who made it leaves the account). Permission **Object Read & Write**, scoped to that one bucket; no Admin permission. Copy the **Access Key ID** and **Secret Access Key** now: the secret is not shown again. The page also shows the S3 endpoint.
4. **CORS**, for the browser's direct upload: bucket > **Settings** > **CORS Policy** > **Add CORS policy** > **JSON** tab, then **Save**. A change can take up to 30 seconds.

   ```json
   [
     {
       "AllowedOrigins": ["https://<your-domain>"],
       "AllowedMethods": ["PUT"],
       "AllowedHeaders": ["Content-Type"],
       "MaxAgeSeconds": 3600
     }
   ]
   ```

   The origin is exactly the API's `WEB_ORIGIN` (in production `https://hexbound.page`; scheme, host and port, no path or trailing slash): change both together. On `shelf-blog-dev` it is `http://localhost:5173`. `Content-Length` needs no entry, because the browser sets it itself. If the upload endpoint returns other headers to send, add them to `AllowedHeaders`.

5. **`r2.dev` URL (local and dev only):** `shelf-blog-dev` > **Settings** > **Public Development URL** > **Enable**, type `allow`, **Allow**. The URL shown is the local `IMAGE_PUBLIC_BASE_URL`. It is rate-limited and uncached.
6. **`img.<your-domain>` (in production `img.hexbound.page`):** `shelf-blog` > **Settings** > **Custom Domains** > **Add**, enter `img.<your-domain>`, **Continue**, **Connect Domain**. The domain must be a zone in the same Cloudflare account as the bucket. Do not CNAME to an `r2.dev` address instead. Stored Post bodies hold no URLs, so changing `IMAGE_PUBLIC_BASE_URL` later needs no data change.
7. **Variables.** Set all five together or none: a partial set is a startup error, so save them in one go. The Blueprint does not add `sync: false` variables to a service that already exists: add them by hand under Render > Environment. Locally they go in `.env`, with the `-dev` bucket's values.

   | Variable                | Production value                                                                     |
   | ----------------------- | ------------------------------------------------------------------------------------ |
   | `R2_ENDPOINT`           | `https://<account-id>.r2.cloudflarestorage.com`, without the bucket name             |
   | `R2_BUCKET`             | `shelf-blog`                                                                         |
   | `R2_ACCESS_KEY_ID`      | From the production token                                                            |
   | `R2_SECRET_ACCESS_KEY`  | From the production token                                                            |
   | `IMAGE_PUBLIC_BASE_URL` | `https://img.<your-domain>`, the custom domain (never the upload endpoint or r2.dev) |

   ADR 0005 keeps `r2.dev` out of production, so until `img.` exists leave **all five** unset on Render.

**Backups do not cover R2** (nothing in `infra/BACKUPS.md` copies it). Losing the bucket means an Admin uploads the images again.

### Web app

Static assets on Cloudflare Workers (`apps/web/wrangler.jsonc`, which names the custom domain). Every Deploy builds it with `API_BASE_URL` as `VITE_API_URL` and runs `wrangler deploy`, once the API release is healthy.

- **The token:** Cloudflare > My Profile > API Tokens > Create Token, template **Edit Cloudflare Workers**, limited to your account and your domain's zone. Store it as the `CLOUDFLARE_API_TOKEN` secret of the `production` Environment, and the account ID (in the dashboard URL) as the `CLOUDFLARE_ACCOUNT_ID` variable.
- The app is served on the bare domain. Don't create a DNS record for it: the first deploy creates it, and refuses to take over an existing one.
- **Security headers:** the build writes `dist/_headers` (`apps/web/src/libs/security-headers.ts`), which Cloudflare applies to every asset. Its Content Security Policy allows the API in `VITE_API_URL` and the inline scripts of `index.html`, so a script Cloudflare injects (Web Analytics, Rocket Loader) is blocked until the policy names it.
- **Error reports:** the deploy gives the build `SENTRY_WEB_DSN` and uploads its source maps with `SENTRY_AUTH_TOKEN`, then deletes them. A failed upload (Sentry down, a bad token) only warns, and that release's web stacks stay minified. **A Deploy fails before releasing the API while either is missing**, so set both before merging the change that reads them:
  1. In Sentry, set up the project `shelf-web` as `shelf-api` was ("Error reports (Sentry)"): IP storage off, the `$user.geo.**` removal rule, one email alert on a new issue or a regression. (Done 2026-12-27.)
  2. Its DSN (Settings > Client Keys) goes in the `SENTRY_WEB_DSN` **variable** of the `production` Environment: it is public, the built page holds it.
  3. Sentry > Settings > Auth Tokens > create an **organization** token (scope `org:ci`), stored as the `SENTRY_AUTH_TOKEN` **secret** of the same Environment. Never on a developer machine or in the repo.
- **Rollback:** the `Rollback` workflow covers the API only. For the web app, revert the commit on `main`.

### Domain and uptime

- `img.<your-domain>`: connected from R2, not by a CNAME (see "Cloudflare R2").
- `api.<your-domain>` CNAME to the Render hostname, **DNS only** (no proxy), then add it as a custom domain in Render.
- `EXPO_PUBLIC_API_URL` in the production profile of `apps/mobile/eas.json` is the `api.` address.
- Two [UptimeRobot](https://uptimerobot.com) HTTP monitors on the domain, every 5 minutes, both alerting by email (both up since 2026-12-27):
  - `https://api.<your-domain>/healthz`: the API is up. The ping also keeps the free instance awake.
  - `https://api.<your-domain>/healthz/bot`: fails with 503 once the bot has been disconnected from Discord for more than 5 minutes. It stays green while no `DISCORD_BOT_TOKEN` is set.
- Render's own health check (`render.yaml`) stays on `/healthz`, so a bot problem never restarts the API.

## Rollback

Actions > **Rollback** > Run workflow with the 40-character SHA of an older commit. Choose a commit whose Deploy released successfully: an image is pushed before its migrations run, so a failed release has one too. Migrations are only promised to work with the release just before (AGENTS.md), so one release back is safe; further back, first check the migrations in between for dropped or renamed columns and new enum values. `/healthz` does not touch the database, so after the rollback also try a page that reads it.

It redeploys the already-published image (no rebuild, no migration), waits for `/healthz` to report that SHA, then points `:latest` at it (the same last step as a Deploy). It refuses a commit that is not on `main` or has no image, before touching Render. Only SHAs that passed through `Deploy` have an image, and only the newest ones keep it: the weekly `Clean up images` workflow keeps `:latest` and the 20 newest others. To go further back, revert on `main` and deploy.

### Deploy and Rollback can race

Nothing freezes deploys. The `production` lock holds one running release and **one waiting**:

- A run that asks for the lock while another is already waiting cancels the waiting one, without failing loudly. A Deploy can cancel a waiting Rollback this way, which takes an earlier Rollback still holding the lock.
- A Deploy that was already running, or that a merge starts, releases whatever `main` holds, after the Rollback. That puts the bad commit back, and moves `:latest` back, unless it has been reverted.

So, in order:

1. Before starting a Rollback, look in Actions for a running or queued **Deploy**, and cancel it (not while its release job is migrating; let that finish).
2. **Do not merge** while a Rollback is queued or running.
3. After the Rollback, check the run is green (not cancelled), then **revert the bad commit on `main` before merging anything else**. If that commit added a migration, keep the migration file and revert the rest: CI refuses a removed migration, and sqlx refuses to run when an applied one is missing.

## Checks to record after the first real deploy

- [x] Render sets `X-Forwarded-For` as expected (one test request; used by rate limiting).
- [ ] Rate limiting tells visitors apart by `CF-Connecting-IP`. After the deploy:
  1. On one network, call `GET <PUBLIC_API_URL>/auth/google/start` in a loop, about twice a second, until it answers `429`, and keep it running. Meanwhile, call it 5 times from a device on another network (a phone on mobile data): none of the 5 may get `429`.
  2. From one network, call it 30 times with a different forged `CF-Connecting-IP` each time, on `<PUBLIC_API_URL>` and again on the `onrender.com` address: each time it must still be limited, or refused before reaching the API.
- [x] Neon's Postgres major (19) matches CI and docker-compose. Keep the backup client on 19 too.
- [x] Image size fits the free instance. Memory use could not be measured (see the table).
- [x] A failing migration leaves the old version serving (by test and step order, not run against production).
- [x] Rollback to an older SHA works without a rebuild.
- [ ] Web sign-in end to end, once the web app is deployed on `<your-domain>` (`WEB_ORIGIN` = `https://<your-domain>`, `PUBLIC_API_URL` = `https://api.<your-domain>`). In a private window:
  1. Open `https://<your-domain>/` signed out: the app shows `/login`. "Sign in with Google" goes to `https://api.<your-domain>/auth/google/start?redirect=/`, then Google, and comes back signed in on the home page with your display name in the header.
  2. In the browser's dev tools, `shelf_session` is set on `api.<your-domain>` only (no `Domain` attribute), with `HttpOnly`, `Secure` and `SameSite=Lax`. `GET /me` from the web app carries it, and its CORS preflight succeeds (no CORS error in the console).
  3. Signed out, open a deeper address (e.g. `https://<your-domain>/?check=1`), sign in: you land back on it, not on home.
  4. Sign out from the user menu: `POST /auth/logout` returns 204, the cookie is gone, and reloading `/` shows `/login`.
  5. With an account that has no Invitation, sign-in ends on `/login` with the neutral "couldn't sign you in" message.

- [ ] Error reports (#373), after `SENTRY_DSN` is set. They need one real error: wait for the first.
  1. `SENTRY_DSN` is set on the API service in Render.
  2. The email arrives for the new issue.
  3. Its stack names functions with their file and line (this is the first proof that the release image keeps them), its release is the SHA `/healthz` reports, and it holds nothing beyond ADR 0015's list.
  4. Claude reads it with the `sentry` CLI and finds its log lines ([`docs/agents/production-logs.md`](../docs/agents/production-logs.md)).
- [ ] Web error reports (#374), after the first Deploy with `SENTRY_WEB_DSN` and `SENTRY_AUTH_TOKEN` set:
  1. The Deploy's web job is green, and `curl -s $APP/assets/<a script of the page>.js.map` answers the app's page, not a map.
  2. On `$APP`, in the browser's console: `setTimeout(() => { throw new Error('check by hand') })`. No Content Security Policy violation appears, and an issue shows up in `shelf-web`.
  3. The email arrives.
  4. The issue names the release (the commit of the Deploy) and the route, and its stack is readable (function, file, line) for a real crash. The console error of step 2 has no app frame: check the stack on the first real one.
  5. The event holds the User UUID, and no address, IP, header or breadcrumb.
  6. Claude reads it with the `sentry` CLI ([`docs/agents/production-logs.md`](../docs/agents/production-logs.md)).
- [ ] Mobile error reports (#375), with the first APK that carries Sentry. Set the token first (`apps/mobile/README.md`, "Source map token"), and check that the Sentry project `shelf-mobile` has IP storage off, the `$user.geo.**` removal rule and the email alert (done 2026-12-27).
  1. The released app has nothing that crashes on demand. On a throwaway branch, never merged and **never published as an update**, add three buttons to the home screen: one `onPress={() => nativeCrash()}` (from `@sentry/react-native`), one `onPress={() => { throw new Error('check by hand'); }}`, and one that sets a state that makes the screen throw while it draws (`if (broken) throw new Error('check the screen');`: React takes this another way than the second). Build it with `eas build --platform android --profile production` and install it on your phone only. Each build gets a higher `versionCode`, so Android will not install the released APK over it: uninstall it first (step 7).
  2. Signed in, press each once, and open the app again after each (a native crash is sent at the next start). The third shows the "Something went wrong" screen.
  3. Each of the three makes an issue in `shelf-mobile` and an email. The JavaScript stacks show function, file and line of this repo, not of a bundle; the native one shows its Java or C++ frames. The release is `dev.lmottet.shelf@<version>+<build>`.
  4. Open the **raw JSON** of the native event (the event's "JSON" link), since our code did not strip it. Read every field: `user` holds the UUID only, with no email, name or IP; no `breadcrumbs`; no attachment (screenshot, view hierarchy); no geo; nothing in `contexts`, `tags`, `extra` or `threads` that names you or the phone's owner, or holds typed text; read the exception's message, which is not scrubbed.
  5. Sign out and press the native button again: `user` may then hold an identifier the SDK made for this installation, and nothing else.
  6. The JavaScript event's `user` is the UUID, and it has the tags `route` (file names, never an address) and no breadcrumbs.
  7. Publish nothing from the branch. Uninstall the throwaway app, then install the released APK and sign in.
  8. After the first over-the-air update from the released APK, check that an error from it has a readable stack and the tag `expo.updates.update_id`.
     Anything unwanted in a native event is removed by a data scrubbing rule in the Sentry project, then recorded here.

Results go here, with the date:

| Check                       | Result                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Date       |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| `X-Forwarded-For`           | Rate-limit bucket follows the entry Render appends, not a client-supplied one. `GET /auth/google/start` (auth limiter, burst 10) was called 30 times per run: with no header, one forged value repeated, and a different forged leftmost value each time, all gave ~11 allowed and ~19 `429`. One early run with varying values gave 22/8 and did not reproduce (cause unknown; a limiter reset from an instance restart is the likely one). The raw header was not observed, so which hop Render appends is inferred, not seen. Unknown routes (the 404 fallback) did not get a `429` in 200 parallel requests, so the global limiter may not cover them. Superseded: the API now keys on `CF-Connecting-IP` (#301), whose check above is still to run. | 2026-12-20 |
| Image size                  | 16.0 MB compressed, linux/amd64 (sum of the layers in the ghcr manifest). Anonymous pull works, so the package is public.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | 2026-12-20 |
| Memory                      | Not measured: Render shows memory and CPU only on paid plans. No crash or out-of-memory restart in the 12 hours of the service's event timeline.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | 2026-12-20 |
| Rollback                    | Ran **Rollback** to the previous image `sha-b05745a` while `ccc56ee` was live: 27 s, no rebuild, no migration, `/healthz` reported `b05745a`. Rolled forward to `ccc56ee` the same way (27 s, `/healthz` reported `ccc56ee`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | 2026-12-20 |
| Rollback after #25          | Ran **Rollback** to `40e0fc8` while `eba92ec` was live, then rolled forward the same way. Both green (55 s and 81 s), `/healthz` reported each SHA, and `:latest` had the digest of that image after each. A SHA that is not on `main`, and a commit on `main` with no image, were both refused in the check job with the release skipped.                                                                                                                                                                                                                                                                                                                                                                                                               | 2026-12-22 |
| Failing migration           | Accepted on evidence, not run on production. `release.yml` tries pending migrations on a Neon branch, then migrates, and only then calls the Render hook, so a failure in either step stops the job first. The test "a failing migration stops the deploy, deletes the branch and prints no data" (`infra/try-migrations.test.mjs`) covers the branch check, with Neon stubbed.                                                                                                                                                                                                                                                                                                                                                                          | 2026-12-23 |
| Web sign-in end to end      | Step 1 (sign in) passed, reported by the maintainer, and in regular use since. Steps 2 to 5 not run.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | 2026-12-23 |
| API error reports (#373)    | Not run: no real API error had happened. `SENTRY_DSN` is set on the service (step 1). Since the deploy of `da349b0` the logs held no `error` line, and signed-in request lines named the User. #373 was closed on the assumption that the rest works: run steps 2 to 4 at the first error.                                                                                                                                                                                                                                                                                                                                                                                                                                                               | 2026-12-28 |
| Web error reports (#374)    | Steps 1, 2, 3, 5 and 6 passed on `da349b0`: a `.map` address answered the app's page; the console error made `SHELF-WEB-1` with no CSP violation; the email arrived; the event held the User UUID, release and route, with no address, IP, header or breadcrumb; the `sentry` CLI read it. Step 4's readable stack waits for a real crash.                                                                                                                                                                                                                                                                                                                                                                                                               | 2026-12-28 |
| Mobile error reports (#375) | Not run: no APK with Sentry built yet (the 2026-12-24 build predates it). `SENTRY_AUTH_TOKEN` is set on EAS (`@lmottet/shelf`, production). #375 was closed on the assumption that it works: run the steps with the first APK, the raw native event above all.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | 2026-12-28 |

### R2 checks

Run on `shelf-blog-dev` on 2026-12-23 (UTC) through the API's own routes, except the browser one. Run that once something on the web origin uploads.

- [x] A presigned `PUT` with signed `Content-Type` and `Content-Length` is accepted.
- [x] The same URL refuses another `Content-Type`.
- [x] The same URL refuses a body of another size.
- [x] The API's signer works against R2 with region `auto`.
- [ ] A browser on the web origin can `PUT` to a presigned URL with no CORS error (repeat on `shelf-blog` in production).
- [x] The scoped token can HEAD, LIST and DELETE.
- [x] A real ListObjectsV2 response is the shape of `apps/api/tests/api/blog/list_objects_v2.xml`.

| Check                            | Result                                                                                     | Date       |
| -------------------------------- | ------------------------------------------------------------------------------------------ | ---------- |
| Signed `PUT` accepted            | 200                                                                                        | 2026-12-23 |
| Wrong type refused               | 403                                                                                        | 2026-12-23 |
| Wrong size refused               | 403 for one byte too many                                                                  | 2026-12-23 |
| Region `auto`                    | Accepted                                                                                   | 2026-12-23 |
| CORS preflight                   | Allowed from `http://localhost:5173` (dev) and `https://hexbound.page` (production)        | 2026-12-23 |
| Browser `PUT` (CORS)             | Not run                                                                                    | not done   |
| Token: HEAD, LIST, DELETE        | All work; deleting a Post emptied its prefix                                               | 2026-12-23 |
| ListObjectsV2 and `LastModified` | Keys percent-encoded (`encoding-type=url`), `LastModified` like `2026-12-23T23:51:16.796Z` | 2026-12-23 |

## Google mobile sign-in (spike outcome, #10)

Question: can the OIDC crate verify a raw mobile ID token? Settled pragmatically: #8 already verifies web ID tokens with `jsonwebtoken` and a cached JWKS (`apps/api/src/auth/google.rs`), not `openidconnect`, because that needs no discovery round trip and handles a token we did not request ourselves. Mobile tokens are plain Google RS256 ID tokens, so `POST /auth/google/mobile` reuses the same verification (`GoogleSignIn`), checking `iss`, `exp` (against the app `Clock`), `email_verified` and the signature, with the audience allow-list `[GOOGLE_MOBILE_AUD]`. Set `GOOGLE_MOBILE_AUD` to the web client ID, and have the app request its ID token with that web client ID as server client ID. The `nonce` field is optional; when sent it must match the token's `nonce` claim.

Mobile app (#55): `@react-native-google-signin/google-signin` 17.0.0, free "original" API, `webClientId` = the web client ID. That API **cannot send a nonce**: `configure()` and `signIn()` take no nonce, and on Android it builds the legacy `GoogleSignInOptions` with only `requestIdToken(webClientId)`. A nonce needs the paid Universal module (Credential Manager), so the app sends `{ id_token }` alone. Expo SDK 58 (React Native 0.88) builds for **Android 7.0, API 24** and up (`minSdk` in React Native's `libs.versions.toml`, unchanged by Expo).
