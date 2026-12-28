# Rust libraries for the Discord bot

Outcome: a dated record. The recommendation was followed (ADR 0006).

Research for [#83](https://github.com/Lmottet/shelf/issues/83), part of the map [#82](https://github.com/Lmottet/shelf/issues/82). Checked 2026-12-21 against crates.io, the repositories and the Discord developer docs.

## Recommendation

Build on **twilight 0.18** (`twilight-gateway`, `twilight-http`, `twilight-model`, `twilight-util`), with **`twilight-interactions` 0.18** for slash command definitions and parsing.

The deciding constraint is `deny.toml`: of the options compared, only twilight is both released on crates.io and passes `cargo deny check` in this workspace.

The price is that there is no command framework. Dispatching commands and button clicks, and reporting their errors, is our own code.

Look again if serenity releases its `next` branch on crates.io: its advisories are already clean, and poise would give us a framework.

## Options

|                       | serenity + poise                                       | serenity `next` + poise `serenity-next` | twilight            |
| --------------------- | ------------------------------------------------------ | --------------------------------------- | ------------------- |
| Latest release        | serenity 0.12.5 (2025-12-20), poise 0.7.1 (2026-10-12) | none, git only                          | 0.18.0 (2026-11-01) |
| `cargo deny check`    | **fails advisories**                                   | **fails sources**                       | passes              |
| MSRV (we use 1.100.1) | 1.74 / 1.82                                            | 1.95                                    | 1.89                |
| Licence               | ISC / MIT                                              | ISC / MIT                               | ISC                 |
| Command framework     | poise                                                  | poise                                   | none                |

Sources: crates.io pages of [serenity](https://crates.io/crates/serenity), [poise](https://crates.io/crates/poise), [twilight-gateway](https://crates.io/crates/twilight-gateway), [twilight-interactions](https://crates.io/crates/twilight-interactions); `Cargo.toml` of [serenity `next`](https://github.com/serenity-rs/serenity/blob/next/Cargo.toml) and [poise `serenity-next`](https://github.com/serenity-rs/poise/blob/serenity-next/Cargo.toml).

Other crates found do not look like candidates: [`vesper`](https://crates.io/crates/vesper) (a twilight command framework) and its old name [`zephyrus`](https://crates.io/crates/zephyrus) were last released in 2024 and 2023, and [`dyncord`](https://crates.io/crates/dyncord) had 122 recent downloads. MSRV and licences rule nothing out.

## Fit with `deny.toml` and the existing API

Method: a scratch copy of the workspace at `origin/main`, each candidate added to `apps/api` with default features, then `cargo deny check` (cargo-deny 0.22.3) with our `deny.toml`. Both released options also pass `cargo check` with toolchain 1.100.1, on Windows.

|                                           | crates in `Cargo.lock` | advisories | bans, licences | sources             |
| ----------------------------------------- | ---------------------- | ---------- | -------------- | ------------------- |
| `origin/main` today                       | 333                    | ok         | ok             | ok                  |
| + twilight (with `twilight-interactions`) | 353                    | ok         | ok             | ok                  |
| + serenity 0.12.5, poise 0.7.1            | 411                    | 7 errors   | ok             | ok                  |
| + serenity `next` (poise not added)       | 373                    | ok         | ok             | git source rejected |

The seven errors are RUSTSEC-2026-0049, -0098, -0099, -0104, -0346, -0349 and -0382. serenity 0.12 pins `tokio-tungstenite` 0.21, which brings `rustls` 0.22 and `rustls-webpki` 0.102.8. It also adds `ring`, a second `rustls` and a second `reqwest` next to the ones the API already uses. Upstream [#3557](https://github.com/serenity-rs/serenity/issues/3557) is still open, and a maintainer wrote in [#3622](https://github.com/serenity-rs/serenity/issues/3622) that `tokio-tungstenite` cannot be bumped on the release branch because it is a public export. Using 0.12 therefore means adding advisory ignores to `deny.toml`.

twilight adds no new duplicate-version warning and no `ring`. It runs on the tokio runtime we already have: a shard is a stream we can poll in a task next to `axum::serve`. One build note: `twilight-gateway`'s default `zstd` feature [compiles C code](https://github.com/twilight-rs/twilight/blob/main/twilight-gateway/Cargo.toml); it can be switched off.

## Events and the message-content intent

All options deliver message, edit and reaction events over the gateway and declare the `MESSAGE_CONTENT` intent ([twilight](https://github.com/twilight-rs/twilight/blob/main/twilight-model/src/gateway/intents.rs)). This is not a differentiator.

On Discord's side:

- Without the intent, message content is empty except for the bot's own messages, DMs to the bot, messages that mention it, and message context menu targets ([Gateway](https://docs.discord.com/developers/events/gateway)).
- Since 2026-06-10, approval is needed only from 10,000 users; below that the intent is switched on in the Developer Portal ([changelog](https://docs.discord.com/developers/change-log)). The Gateway page still also mentions verification for apps in 100+ servers. Neither limit is near for us.
- **Channel obfuscation** has applied to all bots since 2026-11-16: over the gateway, channels the bot cannot view arrive with placeholder metadata and the `CHANNEL_OBFUSCATED` flag; over HTTP they are omitted ([changelog](https://docs.discord.com/developers/change-log), [Channel](https://docs.discord.com/developers/resources/channel)). twilight 0.18 [supports the flag](https://github.com/twilight-rs/twilight/pull/2574). serenity handles it on [`next`](https://github.com/serenity-rs/serenity/pull/3582); we found no such support in 0.12.5.

## Slash commands and buttons

- **twilight**: models and HTTP requests for commands, interaction responses and components. [`twilight-interactions`](https://github.com/baptiste0928/twilight-interactions) derives command definitions and typed option parsing. Buttons are routed by `custom_id` in our own interaction handler ([`twilight-standby`](https://crates.io/crates/twilight-standby) can await one in memory). Recent Discord components are merged on `main`, not necessarily released.
- **poise**: commands are annotated functions, registration and dispatch are built in, and buttons are awaited with [collectors](https://github.com/serenity-rs/poise/blob/current/examples/feature_showcase/collector.rs). A collector is in memory, so a button that must survive a restart needs our own `custom_id` routing here too.

Discord requires a first response [within 3 seconds](https://docs.discord.com/developers/interactions/receiving-and-responding), so Library commands should plan to defer.

## Localisation (FR / EN)

Every option covers it.

- Discord takes `name_localizations` and `description_localizations` on commands, options and choices, with fallback to the default ([Application commands](https://docs.discord.com/developers/interactions/application-commands)).
- `twilight-interactions` has [`name_localizations` and `desc_localizations` attributes](https://github.com/baptiste0928/twilight-interactions/blob/main/twilight-interactions/src/command/mod.rs) fed by our own functions.
- poise carries per-locale names and descriptions and ships [localisation examples](https://github.com/serenity-rs/poise/tree/current/examples/fluent_localization), including Fluent.

For replies, an interaction carries the invoking user's `locale` and the server's `guild_locale` ([Receiving and responding](https://docs.discord.com/developers/interactions/receiving-and-responding)). Ordinary messages are another matter: the User object's [`locale`](https://docs.discord.com/developers/resources/user) is listed under the OAuth2 `identify` scope, and we found nothing saying a bot receives it on a message author. Whatever the library, a functional reply to a plain message needs another source for the language.

## Testing without a live Discord

- **twilight**: handlers take plain model values, so they are ordinary functions. [`twilight_gateway::parse`](https://docs.rs/twilight-gateway/0.18.0/twilight_gateway/fn.parse.html) turns a JSON payload into an event. [`Client::builder().proxy(addr, true)`](https://docs.rs/twilight-http/0.18.0/twilight_http/client/struct.ClientBuilder.html) sends REST calls to a local fake such as `wiremock`, which the API already uses. The gateway also has a [`proxy_url`](https://docs.rs/twilight-gateway/0.18.0/twilight_gateway/struct.ConfigBuilder.html) setting, which should allow a fake gateway (not tried).
- Checked in the scratch workspace: two tests, one parsing a gateway payload from a string and one capturing the `POST /api/v10/channels/1/messages` that `create_message` sends to `wiremock` (rate limiter off), both pass with no token and no network access to Discord.
- **serenity / poise**: REST can be redirected with [`HttpBuilder::proxy`](https://docs.rs/serenity/0.12.5/serenity/http/struct.HttpBuilder.html), but `Context::new` is [`pub(crate)`](https://github.com/serenity-rs/serenity/blob/current/src/client/context.rs), so a test cannot build a `Context` to call a handler with. Logic has to be kept outside handlers.

With any library, keeping the decisions (what to answer, when to react) in functions that know nothing about Discord is what makes them testable.

## Maintenance

- **twilight**: 75 commits on `main` since 2026-06-21; releases 0.17.0 (2025-11), 0.17.1 (2025-12), 0.18.0 (2026-11) ([repository](https://github.com/twilight-rs/twilight)). It is pre-1.0, so expect breaking minor releases.
- **`twilight-interactions`**: third party to the twilight organisation and essentially [one maintainer](https://github.com/baptiste0928/twilight-interactions/graphs/contributors). It tracked 0.18 on the same day. If it stalls, we would write command definitions and parsing by hand on `twilight-model`.
- **serenity**: the release branch had 2 commits since 2026-06-21 and no release for a year; work happens on [`next`](https://github.com/serenity-rs/serenity/commits/next) (55 commits in the same period).
- **poise**: active on both branches ([repository](https://github.com/serenity-rs/poise)).

## Memory

**Not measured**: that needs a bot token and a live connection. We found no published figure.

What can be said: twilight caches nothing unless [`twilight-cache-inmemory`](https://crates.io/crates/twilight-cache-inmemory) is added, and that cache can be limited by [resource type](https://docs.rs/twilight-cache-inmemory/0.18.0/twilight_cache_inmemory/struct.InMemoryCacheBuilder.html). serenity's `cache` feature is on by default and can be disabled. Whether the bot fits in Render's limit belongs to [#84](https://github.com/Lmottet/shelf/issues/84), ideally by measuring a prototype.
