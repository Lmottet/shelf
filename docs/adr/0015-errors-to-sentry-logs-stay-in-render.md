---
status: accepted
---

# Errors go to Sentry, logs stay in Render

**Context**: Nothing said when something broke: the API's logs were read by hand in the Render
dashboard, and the apps reported nothing. The maintainer wants to be told of an error and hand its
investigation to Claude, at no cost (ADR 0009). The spec is issue #365.

**Decision**:

- **Errors** from the API, the web app and the mobile app go to Sentry, on its free plan, which
  emails on each new kind of failure. Its data is in the **EU region**, chosen when the organization
  is created and fixed from then on.
- **Logs** stay in Render, the only copy. Claude reads them with a read-only API key, and reads
  Sentry issues through Sentry's CLI or MCP server.
- **What leaves** is an allow-list: error message and stack, route, request id, release, User UUID
  and platform details (from the web: the browser's name and major version and the system's name,
  never the user agent). No bodies, headers, cookies, query strings or IP addresses. Production only.

**Exception**: the public blog's Worker reports nothing to Sentry; its errors stay in Cloudflare's logs
(ADR 0013).

**Considered**:

- Sentry Logs for the logs too: one place, but the free query window is no longer than Render's, and
  what a crashing process printed last may never be sent.
- A log store (Axiom, Grafana Cloud, Better Stack) fed by a Render log stream: longer retention for
  one more account. Add one if 7 days proves too short.
- Alerts built from logs alone: no grouping of repeated failures, and nothing for the apps.

**Consequences**: Error data goes to a third party, which the privacy page has to say. Logs older
than 7 days are gone. An investigation reads two places, joined by the request id. The free plan has
one seat, email alerts only and 5,000 errors a month, after which errors are dropped until the next
month. The mobile app's native crashes do not pass the JavaScript allow-list: what they carry is
limited by the native SDK's options and Sentry's server-side rules, and may include an SDK
installation id.

**Exit**: the logs depend on nothing new. Leaving Sentry means removing its SDKs; its history is
not worth moving.
