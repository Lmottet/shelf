# Post-deploy runbook

Run it after the first full deploy, and again after any change to sign-in or to a provider (Google, Open Library, Google Books, Render, Neon, Cloudflare). Claude can run it; a person signs in. **Claude never handles a Google password or 2FA.** Placeholders only: record results here, never an email, a token or a cookie.

Below, `$API` is `https://api.<your-domain>` and `$APP` is `https://<your-domain>`.

## From the command line

| #   | Command                                                                                 | Expected                                                                                                                        |
| --- | --------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| 1   | `curl -s $API/healthz`                                                                  | `"status":"ok"` and the SHA of the last green **Deploy** run                                                                    |
| 2   | `curl -sI $API/healthz`                                                                 | `200` (the uptime ping may use `HEAD`)                                                                                          |
| 3   | `curl -sI $API/auth/google/start`                                                       | A redirect to `accounts.google.com` whose `client_id` is the web client and whose `redirect_uri` is `$API/auth/google/callback` |
| 4   | `curl -si $API/me`                                                                      | `401`, `application/problem+json`, code `unauthenticated`                                                                       |
| 5   | `curl -si -X OPTIONS $API/me -H "Origin: $APP" -H "Access-Control-Request-Method: GET"` | `access-control-allow-origin: $APP` and `access-control-allow-credentials: true`                                                |
| 6   | `curl -sI $APP/privacy`                                                                 | `200`: an unknown path answers the web app                                                                                      |
| 7   | `curl -s -o /dev/null -w "%{http_code}" $API/healthz/bot`                               | `200`; `503` means the bot has been disconnected for over 5 minutes                                                             |

## In a browser already signed in to Google

1. Sign in on `$APP` with an Admin's account: "Web sign-in end to end" in [`CHECKS.md`](CHECKS.md).
2. In the browser's console on `$APP`, look up one real ISBN that Hexbound has no Edition for yet, in place of `<isbn>` (a known one is answered from the database without calling any provider). The web app has no lookup screen yet, so call the API:

   ```js
   await (
     await fetch('https://api.<your-domain>/editions/lookup', {
       method: 'POST',
       credentials: 'include',
       headers: { 'content-type': 'application/json' },
       body: JSON.stringify({ isbn: '<isbn>' }),
     })
   ).json();
   ```

   Expected: `found` or `candidate`. `unavailable` means a provider did not answer: check `GOOGLE_BOOKS_API_KEY` and `OPEN_LIBRARY_CONTACT_EMAIL`.

3. `GET /users` the same way (`fetch(url, { credentials: 'include' })`): your role is `admin`.
4. Removal, with a throwaway account that is **not** an Admin: invite it, sign in with it once, then as an Admin, once a person has confirmed the id belongs to the throwaway account, `DELETE /users/{id}` (`method: 'DELETE'`). Expected `204`, the User gone from `GET /users`, and their next sign-in refused. It cannot be undone.

## Backups

Restore the latest backup into a local Postgres: [`BACKUPS.md`](BACKUPS.md), "Restore". Record it in the table there.

## Results

| Date       | Commit  | Result                                                                                                                                                                                                   |
| ---------- | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2026-12-23 | ff11d34 | Command-line rows 1 to 6 passed. Web sign-in step 1 passed (2 to 5 not run). ISBN lookup, user list and restore rehearsal not run. Removal skipped: covered by the API tests only.                       |
| 2026-12-23 | 49a5234 | From the signed-in browser: ISBN lookup found (Open Library); user list answered 200 with the role admin. Backup decryption and restore: success, confirmed by the maintainer (rehearsal in BACKUPS.md). |
