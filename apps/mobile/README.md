# Hexbound mobile app

Expo (SDK 58) app, Android only for now. Conventions for agents: `AGENTS.md` in this folder.

## Variants

Chosen at build time with `APP_VARIANT` (default `development`):

| Variant     | Name           | Package                 | Scheme      | Cleartext HTTP |
| ----------- | -------------- | ----------------------- | ----------- | -------------- |
| development | Hexbound (Dev) | `dev.lmottet.shelf.dev` | `shelf-dev` | allowed        |
| production  | Hexbound       | `dev.lmottet.shelf`     | `shelf`     | blocked        |

Both install side by side. `android/` is generated from `app.config.ts`, so switching variants
locally needs `pnpm exec expo prebuild --clean`.

## Configuration

Copy `.env.example` to `.env`. The app refuses to start, naming the variable, when one is
missing or invalid. `EXPO_PUBLIC_*` values are inlined into the bundle: no secrets.
`.env` is for development only; production values live in `eas.json` (see "Releases").

Google sign-in needs an Android OAuth client matching the build's package and signing key
(`infra/SETUP.md`, Google Cloud). On Android the library autolinks and needs no config plugin: its
plugin only sets up Firebase or the iOS URL scheme, neither used here.

## Session at launch

`src/libs/session/session.ts` decides what a launch shows from what secure storage holds:

- No token: sign-in.
- A token and a cached Me: that User at once, then `/me` re-read in the background (a 401 there
  ends the Session; an unreachable API keeps what is shown).
- A token but no cached Me: the app must ask `/me` first. If the API cannot be reached, sign-in
  shows "unavailable" and the token is **kept** in storage, since an outage is not a sign-out, so
  the next launch tries again. It is no longer sent, though: signing in from that screen starts a
  fresh Session.

`createSession` takes the API connection (`connection` in `src/libs/api`) and attaches its token and
401 handler to it, so the last Session created wins. The app creates one; tests create one per
harness, after `connectApi`. The Session is Me's one owner on this app: screens read `me` from
`useSession`, never from the query cache.

## Language

The app speaks Me's language once the User has a display name, whatever the phone's or Android's
per-app language (`src/libs/i18n/language.ts`). Signed out, and on the display-name step, it follows the
phone. Switching on Home goes through the Session (`switchLanguage`), which saves it to the User.

## Error reports

A production build reports crashes and unexpected API answers to Sentry, project `shelf-mobile`
(ADR 0015). Development builds, local ones included, send nothing. `src/libs/report/` is all of it, but for
the screen shown when one crashes while drawing (`src/features/crash/`), which reports it itself.

- The DSN is public and lives in `eas.json`'s production profile (`EXPO_PUBLIC_SENTRY_DSN`).
  Without it nothing is initialised.
- A JavaScript failure is stripped to an allow-list before it leaves. A **native** crash is sent by
  the native SDK, which never calls into JavaScript: only the options in `src/libs/report/report.ts`
  limit it, and the text of its message is not scrubbed. The native SDK starts with the JavaScript,
  so a crash before that is not reported.
- Stacks are readable only with source maps: a build uploads them itself and an update through
  `update:production`, both with `SENTRY_AUTH_TOKEN` (below). The token is never committed, and never
  in `app.config.ts`, where it would change the fingerprint.

## Android toolchain (Windows)

Uses Android Studio's SDK and its bundled Java (JBR), not a system JDK. Set once, at user level
(PowerShell; never `setx PATH`, which truncates PATH):

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
[Environment]::SetEnvironmentVariable('ANDROID_HOME', $sdk, 'User')
[Environment]::SetEnvironmentVariable('JAVA_HOME', "$env:LOCALAPPDATA\Programs\Android Studio\jbr", 'User')
# Append platform-tools (adb) to the user PATH, keeping its unexpanded %VAR% entries.
$path = (Get-Item HKCU:\Environment).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
if (($path -split ';') -notcontains "$sdk\platform-tools") {
  Set-ItemProperty HKCU:\Environment -Name Path -Value ($path.TrimEnd(';') + ";$sdk\platform-tools") -Type ExpandString
}
```

Open a new terminal afterwards: running processes keep the old values. Check with
`& "$env:JAVA_HOME\bin\java" -version` and `adb version`.

The emulator needs CPU acceleration: install the **Android Emulator hypervisor driver** from
Android Studio's SDK Manager (SDK Tools), or turn on the Windows Hypervisor Platform feature
(admin, reboot). Without it the emulator exits with "x86_64 emulation currently requires
hardware acceleration". A real phone over USB (developer options, USB debugging) works without it.

## Development client

Expo SDK 58 builds for Android 7.0 (API 24) and up.

There is no Expo Go: the app runs in its own development client, rebuilt only when native
dependencies or `app.config.ts` change. JavaScript reloads through Metro.

```sh
pnpm --filter @shelf/mobile android   # prebuild, build, install on the emulator or phone, start Metro
pnpm --filter @shelf/mobile start     # Metro only, for an installed development client
```

Without a device attached, build the APK alone:

```sh
cd apps/mobile
pnpm exec expo prebuild   # writes android/, which is not committed
cd android
./gradlew app:assembleDebug   # APK in app/build/outputs/apk/debug/
```

### Native builds need a newer ninja (Windows)

The SDK's CMake 3.22.1 ships ninja 1.10.2, which cannot handle paths over 260 characters, even
with Windows long paths enabled. With pnpm, the C++ object paths of `react-native-screens` and
`react-native-worklets` contain their `node_modules\.pnpm\<package>@<version>_<hash>` folder twice
and pass 260 from any checkout root. The build then fails with `ninja: error: manifest
'build.ninja' still dirty after 100 tries` or `ninja: error: mkdir(...): No such file or
directory`. A shorter path or a `subst` drive does not fix it: pnpm's links resolve to the real
path.

What works: a copy of that CMake with a newer `ninja.exe` (1.13.2 verified), pointed at from
`android/local.properties`:

1. Copy `%LOCALAPPDATA%\Android\Sdk\cmake\3.22.1` to a folder of your own, for example
   `%LOCALAPPDATA%\shelf-cmake`.
2. Download `ninja-win.zip` from the ninja-build/ninja GitHub releases, and replace `bin\ninja.exe`
   in the copy with the one from the zip.
3. Add `cmake.dir=C\:/Users/<you>/AppData/Local/shelf-cmake` to `apps/mobile/android/local.properties`.
   Add it again after `expo prebuild --clean`, which regenerates `android/`.
4. If a build already failed, delete the stale `android\.cxx` folders under `node_modules\.pnpm\`,
   then rebuild.

## Releases

Production APKs are built on EAS (a personal free Expo account), published as GitHub Releases,
and updated over the air with `expo-updates`. No store, no CI. Why: `docs/adr/0003-*`.

### Production values

`eas.json`'s `production` profile is the only place they live: `APP_VARIANT=production`,
`EXPO_PUBLIC_SENTRY_DSN` ("Error reports"), `EXPO_PUBLIC_API_URL` (the API's `api.` address, see
`infra/SETUP.md`, "Domain and uptime") and `EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID` (the web
client ID; public, it ends up in the APK anyway). EAS applies that `env` to builds only:
`eas update` bundles on your machine and would take `EXPO_PUBLIC_*` from your shell or `.env`,
which hold development values. So never run `eas update` directly; `update:production` (below)
runs it with the profile's values and `.env` turned off. `app.config.ts` refuses to produce a
production config without an `https://` API URL and a real client ID, so a slip fails loudly.
Do not create `EXPO_PUBLIC_*` variables in the EAS dashboard's environments: `eas.json` would
then no longer be the only source.

### Source map token

In Sentry (organization `lmottet`), **Settings > Auth Tokens**, create an **organization** token
(scope `org:ci`). On expo.dev, add it to the project's **Environment variables** as
`SENTRY_AUTH_TOKEN`, environment `production`, visibility **sensitive** (a `secret` one cannot be
read back for updates). Do this **before the next production build, which fails without it**.

A release build of the production variant on your own machine needs the token too, or
`SENTRY_DISABLE_AUTO_UPLOAD=true` to build without uploading.

### One-time setup (human)

1. `npm install --global eas-cli`, then `eas login` with the personal Expo account.
2. The EAS project exists and its id is `EAS_PROJECT_ID` in `app.config.ts`. (`eas init` cannot edit
   a dynamic config, so a new id is pasted there by hand.)
3. Check that `EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID` in `eas.json` is the web client ID
   (`GOOGLE_MOBILE_AUD` on Render).
4. First production build (below). Let EAS generate the keystore when it asks.
5. Back up the keystore: `infra/BACKUPS.md`, "Android release keystore".
6. Create the production Android OAuth client: `infra/SETUP.md`, "Google Cloud: production
   Android client".

### Build and publish an APK

```sh
# 0. SENTRY_AUTH_TOKEN must be set on EAS ("Source map token" above).
# 1. Bump `version` in app.config.ts by hand (the name Users see, e.g. 0.2.0) and commit.
#    versionCode is EAS's: it increments it on every build (appVersionSource: remote).
# 2. Build on EAS from apps/mobile. The CLI prints the build page and, at the end, the APK URL.
eas build --platform android --profile production
# 3. Download the APK, install it on a phone, sign in, check the home screen.
curl -L -o hexbound-<version>.apk <APK URL>
# 4. Publish it, tagged at the commit that was built.
gh release create mobile-v<version> hexbound-<version>.apk --repo Lmottet/shelf --target <commit sha> --title "Hexbound mobile <version>" --notes "What changed for Users."
```

Users install from the release page (Android asks once to allow installs from the browser).

### Over-the-air update

For a JavaScript-only change (screens, strings, the API URL), from a clean checkout of the commit
to ship:

```sh
cd apps/mobile
eas env:exec production "pnpm run update:production"
```

`eas env:exec` hands the command `SENTRY_AUTH_TOKEN` without storing it on this machine. The script
refuses to publish without it, and without a clean checkout of a commit on `origin/main`, which it
fetches.

It publishes to the `production` channel with the profile's values; the message is the last
commit's. It then uploads the update's source maps. If that upload fails, the update is already
live: keep `dist/` and run `eas env:exec production "pnpm run update:production --upload-only"`. An update reaches only APKs whose native code has the same fingerprint (runtime version).
After a native change (a new native dependency, a plugin, most `app.config.ts` edits), build and
publish a new APK instead: an update published for the new fingerprint reaches nobody until
Users install that APK.

The first APK (0.1.0, built 2026-12-24) predates the Sentry SDK (#375), a native change: an update
published from current code does not reach it. Build and publish a new APK first.

Check after publishing: a production build must exist for the runtime version `eas update`
printed, `eas build:list --platform android --build-profile production --runtime-version <it>`.
If none is listed, no phone takes the update. A fingerprint computed on Windows has not yet been compared with one
computed on EAS's Linux builders (unverified until the first update).

### pnpm workspace on EAS

EAS builds from the repo root's `pnpm-lock.yaml`; `eas.json` pins the Node of `.nvmrc` and the
pnpm of `packageManager` (Renovate bumps them together). The first production build (2026-12-24)
worked. On Windows, packaging fails on the local skill links in `.claude/skills/`: move them out of
the repo for the build. If EAS ever cannot install or build the workspace, the fallback in ADR 0003
applies: take `apps/mobile` out of the workspace with its own lockfile, `@shelf/shared` and
`@shelf/contract` copied in or packed, and record it in the ADR.

## Checks

Agents: see the root `AGENTS.md`, "Local checks and CI". A person checking the whole package:

```sh
pnpm --filter @shelf/mobile typecheck   # starts Metro briefly to generate the typed-routes types
pnpm --filter @shelf/mobile lint
pnpm --filter @shelf/mobile test
pnpm --filter @shelf/mobile run doctor
```
