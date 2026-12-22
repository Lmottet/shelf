# Running a permanent Discord connection on the free stack

Research for #84 (map #82), feeding #85 "Bot structure", #86, #87, #88 and #90.
Sources were read on 2026-12-21. Free tiers and Discord policy change, so re-check before building.
Nothing was deployed and no Discord application was created: claims about runtime behaviour come
from documentation, and the ones marked **inferred** or **unverified** need a spike.

Scheduled jobs are covered by #76 ([push-and-scheduling.md][sibling]). This file reuses its
findings and does not redo them.

## Answer in short

- **Yes, it holds at $0, if the bot runs inside the API process.** A second always-on service does
  not fit: one already uses about 744 of the 750 free hours, and background workers have no free
  plan.
- **Do not count on the gateway connection to keep Render awake.** Render spins down after 15
  minutes without _inbound_ traffic. The existing 5-minute `/healthz` ping is what keeps the bot up.
  If the ping stops, the bot goes offline, and nothing on the Discord side can wake it.
- **Every deploy runs two bots at once for at least 60 seconds**, so expect duplicate handling.
  Discord can deduplicate messages (`enforce_nonce`), reactions are idempotent, and a second
  interaction response is refused. None of this needs the database.
- **Never read the database per message, and never poll it.** A chatty group would keep Neon awake
  past its 100 CU-hours. Keep bot content in memory and reload it when an Admin edits it.
- **Restarts are cheap for Discord** (1000 identifies per day) unless the process crash-loops, which
  ends with **Discord resetting the bot token**. Reconnects need backoff.
- **The app needs one privileged intent, Message Content**, which is a portal toggle below 10,000
  users. No review.
- **Memory is the main unknown**: 512 MB and 0.1 CPU, and Render shows no memory graph on Free.

## What the repo has today

- **One web service**, `plan: free`, image from ghcr.io, `healthCheckPath: /healthz`
  (`render.yaml`). No Discord code or secret.
- **The server binary** (`apps/api/src/bin/server.rs`) runs axum only. On SIGTERM it drains and
  **hard-exits after 10 s** (`SHUTDOWN_GRACE`). A gateway task would have to start here and close
  its connection from the same signal.
- **The pool** (`apps/api/src/db.rs`) is lazy, `min_connections(0)`, `idle_timeout` 240 s,
  `max_connections(5)`. It already lets Neon suspend. `/healthz` never touches Postgres.
- **The keep-warm ping** is a setup step in `infra/SETUP.md` ("Domain and uptime"), written against
  `api.<your-domain>`. Whether it is running today was not checked.
- **Memory has never been measured** (`infra/SETUP.md`, checks table). The image is 16.0 MB
  compressed, which says little about memory in use.

## Render

### Does the gateway connection keep the service awake?

"Render spins down a Free web service that goes 15 minutes without receiving any inbound traffic.
This includes both HTTP requests and WebSocket messages from existing connections."
It "spins back up whenever it next receives an HTTP request or new WebSocket connection"
([free][render-free]).

The gateway is a connection the bot **opens**. The docs do not say whether frames received on an
outbound connection count as inbound traffic. **Treat them as not counting** (inferred). It does not
matter while the ping runs, and it must not be relied on if the ping stops. A sleeping bot gets no
events, so only outside HTTP traffic brings it back.

Outbound connections are allowed: web services "can open outbound WebSocket connections over the
public internet" ([websockets][render-ws]).

### Limits

| Fact                  | Value                                                                                                                | Source                                                                  |
| --------------------- | -------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| Instance              | 512 MB RAM, **0.1 CPU**                                                                                              | [compute plans][render-plans]                                           |
| Hours                 | 750 per **workspace** per month; when used up, all free services are suspended until the next month                  | [free][render-free]                                                     |
| One always-on service | 24 h × 31 = 744 h, leaving 6 h                                                                                       | [sibling]                                                               |
| Background workers    | No free plan; the smallest paid compute is $7/month                                                                  | [compute plans][render-plans], [pricing][render-pricing]                |
| Restarts              | "Render might restart a Free web service at any time."                                                               | [free][render-free]                                                     |
| Bandwidth             | 5 GB/month on Hobby; outbound WebSocket messages count. Over it, with no payment method, free services are suspended | [pricing][render-pricing], [websockets][render-ws], [free][render-free] |
| Suspension risk       | A free service that "initiates an uncommonly high volume of traffic" may be suspended                                | [free][render-free]                                                     |

Heartbeats and a friend group's messages are far below both traffic limits (estimate, not
measured).

**Unverified:** whether the overlapping old and new instances during a deploy both consume instance
hours. With a 6 h monthly margin it is worth a look at the usage page after a few deploys. Any other
free service in the same workspace would break the budget outright.

### Deploys and restarts

The zero-downtime sequence for web services ([deploys][render-deploys]):

1. The new instance starts while the old one keeps serving.
2. Once it is healthy, traffic moves to it.
3. "After 60 seconds, Render sends a `SIGTERM` signal" to the old instance.
4. The old instance has 30 s by default (`maxShutdownDelaySeconds`, up to 300) before `SIGKILL`.
   Shelf's own hard exit comes first, at 10 s.

The new process connects to Discord when it starts, so **both bots are connected from then until
the old one's SIGTERM: startup time plus at least 60 s**. Discord allows this: an app "can establish
multiple sessions with the same `[shard_id, num_shards]`" ([gateway][dc-gateway]). That each
session then receives the same events is **inferred** (the docs do not say it outright).

The deploys page lists no free-plan exception to zero-downtime deploys, but no deploy of a bot was
observed here. A restart is "a special manual deploy" of the same commit. Rollback goes through the
same deploy hook, so expect the same overlap (inferred). The docs do not say whether a restart that
Render itself decides on overlaps or leaves a gap.

**Handling the overlap** (design ideas for #85, not documented recipes):

| What the bot does                         | Duplicate protection                                                                                                                                                                                                   | Source                |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------- |
| Sends a message                           | `nonce` + `enforce_nonce: true`: if the same author used that nonce "in the past few minutes", the existing message is returned and none is created. Derive the nonce (≤ 25 characters) from the triggering message ID | [message][dc-message] |
| Adds a reaction                           | `PUT …/reactions/{emoji}/@me`: adding the same one twice leaves one reaction (inferred from the endpoint shape)                                                                                                        | [message][dc-message] |
| Answers a slash command or button         | The second response fails with error 40060, "Interaction has already been acknowledged". Acknowledge **first**, and stop if refused, so side effects run once                                                          | [codes][dc-codes]     |
| Decides randomly whether or what to reply | Seed the choice from the message ID, or two instances roll twice and the odds roughly double                                                                                                                           | design idea           |
| Keeps state (repeater history, silence)   | A new process starts empty. Silence has to be persisted or it is lost on every deploy                                                                                                                                  | design idea           |

Two options to **avoid**:

- A Postgres advisory lock as "only one bot" leader election. Advisory locks are lost when Neon
  suspends the compute ([lifecycle][neon-lifecycle]), and anything that keeps the compute active to
  hold one costs about 186 CU-h.
- Delaying the gateway connection at startup to shrink the overlap. The new process cannot know when
  Render switched traffic, so the delay is a guess, and every restart would add that much downtime.

**Restarts and gaps.** Resuming needs the session ID, sequence number and `resume_gateway_url`
([gateway][dc-gateway]). They live in memory, so a new process identifies afresh and **never sees
messages sent while no bot was connected**. A deploy has no gap (the overlap covers it). A crash, an
unplanned restart or a spin-down does. For a friend group, losing those reactions is acceptable;
timed posts need their own catch-up rule (#90).

## Discord gateway limits

| Fact                      | Value                                                                                                                                    | Source                  |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ----------------------- |
| Identify                  | "1000 `IDENTIFY` calls … in a 24-hour period". Over it, all sessions are terminated, **the bot token is reset** and the owner is emailed | [gateway][dc-gateway]   |
| Remaining budget          | `session_start_limit` from `GET /gateway/bot`                                                                                            | [gateway][dc-gateway]   |
| Resume                    | On opcode 7, a resumable close code, or a dropped connection, to `resume_gateway_url` with the last `seq`                                | [gateway][dc-gateway]   |
| Closing with 1000 or 1001 | Invalidates the session and the bot shows offline. Right for shutdown, wrong for a reconnect                                             | [gateway][dc-gateway]   |
| Do not reconnect          | Close codes 4004 (bad token), 4010–4014 (including 4014, disallowed intent)                                                              | [codes][dc-codes]       |
| Gateway sends             | 120 events per connection per 60 s                                                                                                       | [gateway][dc-gateway]   |
| REST                      | 50 requests/s per bot                                                                                                                    | [rate limits][dc-rates] |
| Invalid requests          | 10,000 401/403/429 responses per 10 min get the **IP** temporarily blocked                                                               | [rate limits][dc-rates] |
| Sharding                  | Required only from 2,500 servers                                                                                                         | [gateway][dc-gateway]   |

- Each deploy or restart costs one identify, so normal operation is nowhere near 1000. A crash loop
  or a hand-written reconnect loop could get there. Use the library's reconnect with exponential
  backoff, stop on the fatal close codes, and keep a bot failure from killing the API.
- Render's "Outbound IP ranges are shared across all services in the same region"
  ([outbound IPs][render-ips]), so an IP block caused by a neighbour is conceivable. How often that
  happens is unknown.

## Memory

The ceiling is 512 MB and CPU is 0.1 ([compute plans][render-plans]). Nothing here measures the
API's footprint or any Discord library's, and Render's memory graph is paid-only
(`infra/SETUP.md`). For a few servers a Rust gateway client should fit comfortably, but that is an
**expectation, not a finding**. #83 compares libraries; prefer one whose member and message cache
can be limited or switched off, and measure locally with a real test server before launch.

An out-of-memory kill would take the API down with the bot, since they share the process.

## Neon compute

- Free: 100 CU-hours per project per month; suspends after 5 minutes idle and this cannot be turned
  off; over the allowance, compute is suspended until the next period ([pricing][neon-pricing]).
  Minimum size 0.25 CU ([computes][neon-computes]).
- A connected gateway costs Neon **nothing** by itself. Only queries do.
- Idle pool connections are not the problem: Neon closes "truly inactive connections" when it
  suspends ([lifecycle][neon-lifecycle]).

| Database use by the bot                                      | Neon awake      | CU-h/month                                   | Fits 100?                     |
| ------------------------------------------------------------ | --------------- | -------------------------------------------- | ----------------------------- |
| Per message, group chatting 16 h a day with gaps under 5 min | ~480 h          | ~120                                         | **No**                        |
| Per message, isolated messages (each ~5 min awake)           | 5 min each      | ~0.021 each: ~4,800 such messages use it all | Depends on chatter; too close |
| Polling every 5 min or faster                                | ~744 h          | ~186                                         | **No** ([sibling])            |
| Load at startup, reload after an Admin edit                  | minutes         | negligible                                   | Yes                           |
| Per slash command (`/link`, Library commands)                | 5 min per burst | small                                        | Yes                           |
| Hourly tick for timed posts                                  | ~62–75 h        | ~15–19                                       | Yes ([sibling])               |

The figures are ceilings on the bot alone; User traffic on the API comes on top.

So: **bot content, triggers and server settings are cached in memory.** Because the Admin API and
the bot are one process, an edit can refresh the cache directly, with no polling and no
`LISTEN/NOTIFY` (listeners are lost on suspend, [lifecycle][neon-lifecycle]).

Timed posts: use #76's in-process ticker (next due time in memory plus an hourly safety tick).
`enforce_nonce` only covers a few minutes, so at-most-once across restarts needs a claim row in the
database. That is rare enough to cost nothing. Posting needs only REST, not the gateway.

## Alternatives

| Option                                   | Verdict                                                                                                                                                                                |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Bot inside the API process** (gateway) | **Works at $0.** The recommendation                                                                                                                                                    |
| Separate free web service for the bot    | No: two always-on services need ~1,488 h against 750                                                                                                                                   |
| Separate background worker               | No free plan ($7/month)                                                                                                                                                                |
| **HTTP interactions only, no gateway**   | Partial. Slash commands and buttons arrive as HTTP requests, and timed posts use REST. **Reactions to ordinary messages are impossible**: `MESSAGE_CREATE` comes only over the gateway |
| Other free hosts for the bot             | Not researched                                                                                                                                                                         |

About HTTP interactions: gateway and HTTP delivery are "mutually exclusive"
([interactions][dc-interactions]). HTTP needs Ed25519 signature checks, and Discord removes the
endpoint if they fail ([overview][dc-interactions-overview]). The first response is due within 3
seconds ([interactions][dc-interactions]), which a Render cold start (about a minute) misses. Its one
advantage in a hybrid: Render routes each interaction to a single instance, so deploys cause no
duplicate commands. The 40060 rule makes that advantage small. Not worth it.

## What Discord requires of the application

### Intents

| Intent            | Why                                                                               | Privileged |
| ----------------- | --------------------------------------------------------------------------------- | ---------- |
| `GUILDS`          | Servers and channels                                                              | No         |
| `GUILD_MESSAGES`  | `MESSAGE_CREATE`, `MESSAGE_UPDATE` (the "eyes on edit" reaction)                  | No         |
| `MESSAGE_CONTENT` | Text of messages that don't mention the bot: greeting, repeater, keyword triggers | **Yes**    |
| `DIRECT_MESSAGES` | Only if the bot reacts in DMs (#86)                                               | No         |

Source: [gateway][dc-gateway]. `GUILD_MEMBERS` and `GUILD_PRESENCES` are not needed by anything
decided so far; #89 (birthdays) may need `GUILD_MEMBERS`, also privileged. Without Message Content the text fields are empty, except in DMs, in messages that
mention the bot, and in the bot's own messages. Asking for it without enabling it in the Developer
Portal closes the connection with 4014. Slash commands need no intent.

**Review:** since 2026-06-10 the threshold is users, not servers: below 10,000 unique users who can
see the app, privileged intents are a portal toggle
([privileged intent review][dc-intent-review], [change log][dc-changelog]). App verification is now a
separate process ([change log][dc-changelog]). Some of the gateway page still words intent approval
in terms of verification. **Unverified:** the server count at which an unverified bot stops being
able to join (long documented as 100; the help-centre page refused the fetch). Either way, a few
friends' servers are far below every threshold.

### Install and permissions

- **Scopes:** `bot` (which includes `applications.commands` by default). A server install needs
  no redirect URI or user token ([OAuth2][dc-oauth]), so inviting the bot needs no OAuth code in
  the API. Account linking (#91) is a separate question.
- **Installation context:** server install (`GUILD_INSTALL`) only. The installer needs
  `MANAGE_GUILD` ([application][dc-application]).
- **Public or private:** with "Public Bot" off, only the app owner can add it
  ([application][dc-application]); with it on, anyone with the URL can ([OAuth2][dc-oauth]). If
  friends who aren't the owner must invite it, it has to be public, so #86 should decide what an
  unknown server gets.
- **Permissions** ([permissions][dc-permissions]):

  | Permission                             | Value     |
  | -------------------------------------- | --------- |
  | View Channel                           | `1 << 10` |
  | Send Messages                          | `1 << 11` |
  | Send Messages in Threads               | `1 << 38` |
  | Read Message History (needed to react) | `1 << 16` |
  | Add Reactions                          | `1 << 6`  |
  | Embed Links (image links)              | `1 << 14` |

  Together: `permissions=274877992000`. Add Attach Files or Use External Emojis only if #87 or #88
  needs them. No Administrator.

### Secrets

One new secret, the bot token, as a `sync: false` variable in `render.yaml`. An unset token should
mean "no bot", so local runs and CI start without Discord.

## Unverified, to check in a spike

- Memory and CPU of the API plus a gateway client on 512 MB / 0.1 CPU.
- That a deploy really produces two connected bots, for how long, and that `enforce_nonce` and 40060
  absorb it.
- Whether deploy overlap counts twice against the 750 hours.
- Whether gateway traffic resets Render's 15-minute timer (assumed not).
- How often Render restarts the free instance on its own.
- The unverified-bot server cap.

## Open questions for the map

- **What keeps the bot online before there is a domain?** The ping is written against
  `api.<your-domain>`. It can point at the `onrender.com` address now. It becomes a hard
  requirement of the bot, and someone should be alerted when it fails.
- #85: in-process is all but forced by the $0 constraint. A bot failure must not take the API down.
- #86, #87: server settings and content are cached in memory and refreshed on Admin writes.
- #88, #90: persist "silence"; decide what a missed or duplicated timed post looks like.
- #89: does it need `GUILD_MEMBERS` (member list, someone leaving a server)? It is privileged too.
- #86: public or private bot, and what an unknown server gets.
- Developing and testing: a second bot application is needed anyway, because a local run on the
  production token would be one more live bot answering.

[sibling]: https://github.com/Lmottet/shelf/blob/research/push-and-scheduling/docs/research/push-and-scheduling.md
[render-free]: https://render.com/docs/free
[render-deploys]: https://render.com/docs/deploys
[render-ws]: https://render.com/docs/websocket
[render-plans]: https://render.com/docs/compute-plans
[render-pricing]: https://render.com/pricing
[render-ips]: https://render.com/docs/outbound-ip-addresses
[neon-pricing]: https://neon.com/pricing
[neon-computes]: https://neon.com/docs/manage/computes
[neon-lifecycle]: https://neon.com/docs/introduction/compute-lifecycle
[dc-gateway]: https://docs.discord.com/developers/events/gateway
[dc-codes]: https://docs.discord.com/developers/topics/opcodes-and-status-codes
[dc-rates]: https://docs.discord.com/developers/topics/rate-limits
[dc-message]: https://docs.discord.com/developers/resources/message
[dc-interactions]: https://docs.discord.com/developers/interactions/receiving-and-responding
[dc-interactions-overview]: https://docs.discord.com/developers/interactions/overview
[dc-intent-review]: https://docs.discord.com/developers/gateway/getting-started-with-privileged-intent-review
[dc-changelog]: https://docs.discord.com/developers/change-log
[dc-oauth]: https://docs.discord.com/developers/topics/oauth2
[dc-application]: https://docs.discord.com/developers/resources/application
[dc-permissions]: https://docs.discord.com/developers/topics/permissions
