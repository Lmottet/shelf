# Push notifications & scheduled jobs on a $0 stack

Outcome: a dated record. Reminders are sent by the API, not scheduled on the phone as recommended below, and Hexbound now has a domain.

Research for #76 (map #69), feeding the grilling ticket #77 "Notifications & reminders".
Sources were read on 2026-12-21. Free tiers change, so re-check the linked pages before building.

## Answer in short

- **Reminders before a Meeting**: the cheapest path that works is a **notification scheduled on the
  phone** (`expo-notifications`, local trigger). It needs no server tick and costs no Neon compute.
  It does need the exact-alarm permission on Android 14+, and a change to a Meeting only reaches the
  phone when the app next syncs or a push arrives.
- **Event pushes** (invited, Meeting changed or cancelled, RSVP nudges): the **Expo Push Service**
  is free, and FCM is free on Firebase Spark. The API sends them inline when the event happens
  (it's awake then), so no scheduler is needed. This is Android only. iOS needs a paid Apple
  Developer account, so it's out at $0.
- **Server-side timed jobs** (RSVP reminders, receipt checks, a fallback for missed local
  reminders): **the trigger is not the constraint. Neon's 100 CU-hours are.** Render is already
  kept warm by the 5-minute uptime ping, so an in-process tokio ticker in the API is viable at $0
  and needs nothing external. But any tick that queries Neon more often than every 5 minutes keeps
  the database awake around the clock: 744 h × 0.25 CU = **186 CU-h, which is more than the
  100 CU-h free allowance**. Tick **hourly** (about 15–62 CU-h), or keep the next due time in
  memory and touch the database only when it arrives.
- **External triggers**, if the warm-keeping ping is ever dropped, all work at $0 but don't change
  the Neon arithmetic:
  - **Cloudflare Workers cron**: per-minute schedule, a 15-minute wall-time limit that rides out a
    Render cold start. The best external option.
  - **GitHub Actions `schedule`**: 5-minute minimum, delayed or dropped under load, disabled after
    60 days of inactivity.
  - **cron-job.org**: its 30 s timeout is shorter than a Render cold start.
  - **Neon pg_cron**: not viable on Free.
  - **Neon Function Triggers**: they fire while the database is scaled to zero, but they mean a
    second (JS) runtime, and how they fit the Free plan's capacity-hours is unchecked.
- **Email**: **there is no existing sender.** `apps/api/src/email.rs` only parses addresses. Email
  is greenfield, and every candidate (e.g. Resend Free: 3,000/month, 100/day) **needs a verified
  domain**, which Shelf doesn't have yet. Email is not available at $0 until the domain exists.

## What the repo has today

- **No push client.** `apps/mobile/package.json` has no `expo-notifications`. `app.config.ts` has
  `EAS_PROJECT_ID = undefined`, and `getExpoPushTokenAsync` needs it ([setup][expo-setup]: projectId
  "is used to attribute Expo push token to the specific project"). There is no `google-services.json`.
- **Push is a native change, so it needs a new APK.** Under ADR-0003, `expo-notifications` and the
  `googleServicesFile` change the fingerprint. An over-the-air update can't deliver them, so every
  User installs one more APK by hand. Fold it into the next planned APK.
- **No email sender.** `apps/api/src/email.rs` is the `Email` address type (parse and normalise).
  `config.rs` has no mail settings, `render.yaml` no mail key, and Invitations are an allow-list
  checked at first login, not a sent email. `reqwest` (rustls) is already a dependency, so an HTTP
  email API or the Expo push API needs no new HTTP client.
- **Render is kept warm.** `infra/SETUP.md` ("Domain and uptime") sets an uptime ping on `/healthz`
  every 5 minutes. `/healthz` (`router.rs`) does **not** touch the database, so the ping keeps
  Render up without waking Neon.
- **There are scheduled workflows already**: `infra/backup/backup.yml` (nightly) and `advisories.yml`.
  `infra/BACKUPS.md` already records the 60-day pause.

## Push notifications

### Expo Push Service

| Fact                | Value                                                                                                                               | Source                                |
| ------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| Cost                | "There is no cost associated with sending notifications through Expo push notification service."                                    | [FAQ][expo-faq]                       |
| Rate                | 600 notifications/s per project                                                                                                     | [FAQ][expo-faq], [sending][expo-send] |
| Batch               | up to 100 messages per `POST https://exp.host/--/api/v2/push/send`; up to 1000 ids per `getReceipts`                                | [sending][expo-send]                  |
| Tickets vs receipts | Ticket `ok` = Expo accepted it. A receipt (fetch it about 15 min later) = FCM/APNs accepted it. **Receipts are cleared after 24 h** | [sending][expo-send]                  |
| Guarantee           | At-least-once ("duplicate delivery is more likely than no delivery"); **no SLA**                                                    | [sending][expo-send]                  |
| Payload             | ≤ 4096 bytes                                                                                                                        | [sending][expo-send]                  |
| Priority            | Android defaults to `normal`, which "may be delayed on sleeping devices". Use `high` for time-sensitive reminders                   | [sending][expo-send]                  |
| TTL                 | Default 4 weeks; a very low TTL can stop delivery to dozing Android devices                                                         | [sending][expo-send]                  |
| Auth                | Optional "enhanced push security" access token (`Authorization: Bearer`), turned on in the Expo dashboard. Recommended              | [sending][expo-send]                  |
| Retries             | Exponential backoff on network errors, 429 and 5xx; don't retry 400                                                                 | [sending][expo-send]                  |

**Token lifecycle** ([FAQ][expo-faq]): an `ExpoPushToken` "never expires". It survives app
upgrades. **On Android, a reinstall may change it.** It also changes if `applicationId` changes, so
`.dev` and production are separate tokens. On uninstall, Expo returns `DeviceNotRegistered` in the
ticket or receipt. The server must stop sending to that token and delete it. This calls for a
token table keyed per device (or per Session), upserted at every app start, and pruned on
`DeviceNotRegistered` and on Session revocation. That design belongs to #77.

**Android requirements:**

- **FCM V1 credentials** ([FCM credentials][expo-fcm]): create a Firebase project, generate a
  service-account key, and upload it to EAS (`eas credentials`, Android > production > FCM V1). Keep
  the key out of git. `google-services.json` is committed and set as `android.googleServicesFile`.
- **Firebase cost**: Cloud Messaging is a no-cost product, and Spark needs "No payment method"
  ([Firebase pricing][firebase-pricing]).
- **Sideloaded APKs are fine**: "you are not limited to deploying your Android apps through Google
  Play Store". But **"FCM clients require devices running Android 7.0 or higher that also have the
  Google Play Store app installed"** ([FCM Android client][fcm-client]). A User on a de-Googled
  phone (e.g. GrapheneOS without Play, Huawei) gets no push. Email or local reminders are the
  fallback.
- **Development build required**: remote push "is unavailable in Expo Go on Android from SDK 53"
  ([expo-notifications][expo-notif]).
- **Android 13+ permission prompt**: it "will not appear until at least one notification channel is
  created". Create the channel before asking for the token ([expo-notifications][expo-notif]).

**iOS**: "A paid Apple Developer Account is required to generate credentials" ([setup][expo-setup]).
That breaks the $0 budget, and ADR-0003 ships Android APKs only (`app.config.ts`: "Android only for
now"). iOS push stays out of scope until iOS distribution is decided.

**Alternative**: send directly to FCM HTTP v1 with the device token (`getDevicePushTokenAsync`,
[FAQ][expo-faq]). That removes the dependency on Expo's service, but the API would hold a Google
service-account key and do OAuth for FCM itself. It's not worth it for 10–50 Users.

### Device-local scheduled notifications

`scheduleNotificationAsync` supports date, daily and time-interval triggers on Android
([expo-notifications][expo-notif]). They fire with no server and no network:

- **Precision**: "Without this permission [`SCHEDULE_EXACT_ALARM`], scheduled notifications arrive
  at an approximate time", and "Android 14 (API level 34) and later deny it by default for newly
  installed apps". The app must call `requestExactAlarmPermissionsAsync` or accept approximate
  times. For a reminder an hour or a day before a Meeting, approximate is probably fine.
- **Reboot**: `RECEIVE_BOOT_COMPLETED` is added automatically so schedules come back after a restart.
- **Staleness**: the phone only learns about a moved or cancelled Meeting when the app syncs. Pair
  it with a server push on change or cancel, which the app (or the User) can act on. Note that a
  plain notification push doesn't run JS to reschedule. Rescheduling happens at the next app open.
- **Local notifications also work in Expo Go** ([expo-notifications][expo-notif]).

## Firing timed jobs while the stack "sleeps"

### The real budget: Neon compute

- **Neon Free**: 100 CU-hours per project per month. Scale to zero is "Always enabled on Free
  (suspends after 5 min, cannot be turned off)". When the allowance runs out, compute is suspended
  until the next billing period ([Neon pricing][neon-pricing]).
- **Render Free**: spins down after 15 min without inbound traffic. Spin-up takes "about one
  minute". 750 instance-hours per workspace per month; when they run out, all free services are
  suspended. Cron jobs and background workers are not Free-eligible ([Render free][render-free]).
  One always-on service uses about 744 of the 750 hours, so a second warm free service is not
  affordable.

Arithmetic, at the minimum 0.25 CU (ADR 0009 gives the same formula):

| Database tick                             | Neon awake                          | CU-h/month | Fits 100?                                                   |
| ----------------------------------------- | ----------------------------------- | ---------- | ----------------------------------------------------------- |
| Every 1–4 min                             | ~744 h                              | ~186       | **No**: the database is suspended for the rest of the month |
| Every 5 min                               | borderline (suspends at 5 min idle) | up to ~186 | **No**, in practice                                         |
| Every 15 min                              | ~5–6 min per tick ≈ 1/3 of the time | ~60        | Tight. User traffic comes on top                            |
| Hourly                                    | ~5–6 min/h ≈ 62–75 h                | ~15–19     | Yes                                                         |
| In-memory "next due" + wake only when due | ~5 min per due event                | negligible | Yes                                                         |

The cheapest server design: at startup and after every write that creates or changes a scheduled
item, compute the earliest `due_at` and keep it in memory. Sleep until then, or until a safety tick
(e.g. hourly), whichever comes first. Process the due rows in the database with an idempotent claim
(`UPDATE … SET sent_at = now() WHERE sent_at IS NULL … RETURNING`). The claim matters because Expo
and every trigger below may deliver twice.

### The options

| Option                                                                            | Cost                                                                                                                       | Precision                                                                                                                                           | Wakes Render?                                                                                                            | Failure modes                                                                                                                                                                                                                                       | Source                                                                                                                                                                       |
| --------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **In-process tokio ticker** in the API (relies on the existing 5-min uptime ping) | $0, no new service                                                                                                         | Seconds while warm                                                                                                                                  | n/a (already warm)                                                                                                       | If the ping stops (UptimeRobot outage, ping lapses), Render sleeps after 15 min and the ticker stops with it. A redeploy or restart loses in-memory state, so recompute at startup. Also a 750 h budget risk if a second free service is ever added | [Render free][render-free], [UptimeRobot][uptimerobot] (Free: 50 monitors, 5-min interval, commercial use OK)                                                                |
| **Cloudflare Workers Cron Trigger** → `POST /internal/tick`                       | $0 (Free: 100k req/day, **5 cron triggers per account**, 10 ms CPU, 15 min wall time)                                      | Per minute, UTC. Changes take up to 15 min to propagate, and invocations "can be missed until propagation completes". No stated precision guarantee | Yes. The 15-min wall time covers the ~1 min cold start                                                                   | A new account and runtime to maintain. A shared secret on the tick route                                                                                                                                                                            | [CF cron][cf-cron], [CF limits][cf-limits]                                                                                                                                   |
| **GitHub Actions `schedule`** → curl the tick route                               | $0 (standard runners free on public repos)                                                                                 | Minimum 5 min. "Can be delayed during periods of high loads", worst at the top of the hour. "Some queued jobs may be dropped"                       | Yes. The job can wait out the cold start                                                                                 | **Disabled after 60 days without repo activity** (public repo). Only runs on the default branch. Dropped runs                                                                                                                                       | [GH events][gh-schedule], [GH billing][gh-billing]                                                                                                                           |
| **cron-job.org** → tick route                                                     | $0                                                                                                                         | Per minute. "Slight delays can occur during peak hours"                                                                                             | Only partly. **The 30 s request timeout is shorter than Render's ~1 min spin-up**, so the first call after a sleep fails | Third-party account. Fair-use clause. Email alert on failure                                                                                                                                                                                        | [cron-job.org FAQ][cronjob]                                                                                                                                                  |
| **Neon pg_cron**                                                                  | —                                                                                                                          | —                                                                                                                                                   | —                                                                                                                        | **Not viable**: "pg_cron runs only while the compute is active". Free compute can't stay on. It also can't make HTTP calls to Expo without `pg_net` (not documented on that page)                                                                   | [Neon pg_cron][neon-pgcron]                                                                                                                                                  |
| **Neon Function Triggers** (scheduled)                                            | Functions on Free: "10 active Capacity-Hours, 400 waiting Capacity-Hours, and 1 million invocations per project per month" | Per minute, UTC only. No precision guarantee. Slower on a cold start                                                                                | No. It could call Expo directly and wake only Neon                                                                       | **A second runtime (JS/TS on Node) beside the Rust API**, which duplicates the send logic. Free-plan fit and maturity are not confirmed on the trigger pages. Redelivery and out-of-order delivery possible; retries up to 72 h                     | [Neon schedule][neon-schedule], [Neon triggers][neon-triggers], [Neon functions][neon-functions], [Neon overview][neon-fn-overview] (Frankfurt `aws-eu-central-1` supported) |
| **UptimeRobot itself as the tick** (point a monitor at a tick URL)                | $0                                                                                                                         | 5 min                                                                                                                                               | Yes                                                                                                                      | Hijacks a monitor. Status ≠ job. Ticking every 5 min keeps Neon awake (see the table above)                                                                                                                                                         | [UptimeRobot][uptimerobot]                                                                                                                                                   |

Every external trigger goes through the API, which goes through Neon. None of them escapes the
CU-hour arithmetic. Only device-local scheduling and Neon Functions avoid waking something.

## Email

- There's no sender to reuse. `email.rs` is address parsing (see "What the repo has today").
- **Resend Free**: 3,000 transactional emails per month, **100 per day**, 3 domains, DKIM/SPF/DMARC
  included ([Resend pricing][resend-pricing]). "You must add and verify at least one domain to send
  emails with Resend" ([Resend domains][resend-domains]). The domain is still undecided (map #69
  "Out of scope"; `infra/SETUP.md` uses `<your-domain>`), so email is blocked on owning a domain.
  A domain costs money unless one is already owned.
- 100/day is enough for 10–50 Users if email is a fallback or digest channel, not the default for
  every event. A Meeting invite to 50 people uses half a day's quota.
- Sending is a `reqwest` POST from the API, the same shape as the Expo push call.
- Other providers (Brevo and others) were not checked in primary sources here.

## Recommendation for #77

1. **Android push through Expo**: one new APK carrying `expo-notifications`, the FCM V1 key in EAS,
   `google-services.json`, and a real `EAS_PROJECT_ID`. Send on events, inline in the request that
   causes them.
2. **Reminders before a Meeting scheduled on the device.** On change or cancel, send a push and
   reschedule at the next app sync.
3. **Server-side tick for the rest** (RSVP nudges, receipt sweep within 24 h, `DeviceNotRegistered`
   pruning): an in-process ticker using in-memory next-due plus an hourly safety tick, made
   idempotent. Optionally, a Cloudflare cron as a belt-and-braces wake-up if the uptime ping is
   ever dropped.
4. **Email deferred** until a domain exists, then Resend (or similar) as an opt-in fallback.
5. **iOS push out** until iOS distribution is decided. It needs the paid Apple account.

## Open questions for #77

- Is "approximate" good enough for local reminders, or does the app ask for the exact-alarm
  permission?
- Are push tokens kept per Session or per device? And are they pruned when a Session is revoked?
- Does a tick route exist (shared-secret auth, rate-limited) for an external trigger, or does the
  in-process ticker plus the uptime ping suffice?
- Will Shelf have a domain? That decides whether email exists at all.

[expo-send]: https://docs.expo.dev/push-notifications/sending-notifications/
[expo-setup]: https://docs.expo.dev/push-notifications/push-notifications-setup/
[expo-faq]: https://docs.expo.dev/push-notifications/faq/
[expo-fcm]: https://docs.expo.dev/push-notifications/fcm-credentials/
[expo-notif]: https://docs.expo.dev/versions/latest/sdk/notifications/
[firebase-pricing]: https://firebase.google.com/pricing
[fcm-client]: https://firebase.google.com/docs/cloud-messaging/android/client
[render-free]: https://render.com/docs/free
[gh-schedule]: https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows
[gh-billing]: https://docs.github.com/en/billing/concepts/product-billing/github-actions
[cf-cron]: https://developers.cloudflare.com/workers/configuration/cron-triggers/
[cf-limits]: https://developers.cloudflare.com/workers/platform/limits/
[neon-pgcron]: https://neon.com/docs/extensions/pg_cron
[neon-pricing]: https://neon.com/pricing
[neon-schedule]: https://neon.com/docs/compute/functions/triggers/schedule
[neon-triggers]: https://neon.com/docs/compute/functions/triggers/overview
[neon-functions]: https://neon.com/functions
[neon-fn-overview]: https://neon.com/docs/compute/functions/overview
[cronjob]: https://cron-job.org/en/faq/
[uptimerobot]: https://uptimerobot.com/pricing/
[resend-pricing]: https://resend.com/pricing
[resend-domains]: https://resend.com/docs/dashboard/domains/introduction
