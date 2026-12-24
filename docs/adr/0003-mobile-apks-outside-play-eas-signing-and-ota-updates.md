---
status: accepted
---

# Mobile releases: APKs outside Play, signed by an EAS-held key with an offline backup, with over-the-air updates from the first build

**Context**: Shelf's Android app (`apps/mobile`, Expo) goes to a small, invited circle of Users. It
needs a way to reach their phones, a signing key, and a way to ship fixes. There is no budget, no
company, and one maintainer who builds releases by hand.

**Decision**:

- **Distribution**: production builds are APKs (not AABs), built on EAS with a personal free Expo
  account, and published as GitHub Releases on the public repo, tagged `mobile-v<version>`. No store
  submission. EAS increments `versionCode`; the version name is bumped by hand.
- **Signing**: EAS generates and holds the release keystore. It is downloaded once, encrypted with
  `age` to the same key as the database backups, and kept in the private `shelf-ops` repo and in
  one place away from GitHub. It is never committed to the public repo, encrypted or not
  (`infra/BACKUPS.md`, "Android release keystore").
- **Updates**: `expo-updates` is in the first production build. It listens on the `production`
  channel only; the development variant has it disabled. The runtime version comes from the
  `fingerprint` policy. Updates are published by hand with `update:production`, which pins the
  production `EXPO_PUBLIC_*` values from `eas.json` (`apps/mobile/README.md`, "Releases").
- **Workspace**: the app stays a member of the pnpm workspace, and EAS builds it from the root
  lockfile, with Node and pnpm pinned in `eas.json`. Fallback if EAS cannot: `apps/mobile` leaves
  the workspace with its own lockfile. This ADR is amended if that happens.

**Why**:

- **Outside Play.** A Play developer account costs a fee and asks for identity checks, review, a
  privacy policy and, for new personal accounts, a closed test with many testers before production.
  That is a lot for an app shared with a handful of invited Users. An APK on a GitHub Release costs
  nothing and needs no review. Users allow installs from their browser once.
- **The key is the app's identity.** Android installs an update over an existing app only when the
  new APK is signed with the same key. Losing the key means no new APK can ever install over the
  installed apps: every User must uninstall (losing local data) and reinstall. Leaking it lets
  anyone sign a fake APK that Android accepts as an update of Shelf, with access to its data and
  stored Session. Out of Play, there is no Play App Signing to recover from either.
- **EAS custody plus an offline copy.** EAS stores the key for builds, so it never sits on a
  laptop, and nothing in CI or the repo can leak it. One `age`-encrypted copy, offline, covers the
  loss of the Expo account or of EAS itself, using the key and routine the database backups already
  have.
- **Over-the-air updates now, not later.** An APK only takes updates if `expo-updates` was built
  into it. Adding it later would need one more APK that every User installs by hand before any
  update could reach them. Out of Play there is no auto-update, so without it every fix would mean
  asking each User to download a new APK. The fingerprint policy derives the runtime version from
  the native code, so an update never reaches an APK whose native side it doesn't match.

## Considered Options

- **Google Play (internal or closed testing).** Rejected: fees, identity verification and review
  for a handful of invited Users. Play App Signing would have been the one real gain.
- **A keystore generated locally and kept in the repo or CI secrets.** Rejected: one more place a
  key can leak, and EAS already does the custody.
- **EAS custody alone.** Rejected: one account lockout or service change away from every User
  reinstalling.
- **Over-the-air updates later.** Rejected: see above; the cost of adding them grows with every
  User who installs an APK without them.
- **A manual runtime version (`appVersion` policy).** Rejected: forgetting a bump after a native
  change would ship an update that crashes old APKs. The fingerprint is computed, not remembered.
- **A standalone app with its own lockfile now** (as the Expo template did). Not chosen: the app
  uses `@shelf/shared` and `@shelf/contract` from the workspace. Kept as the fallback.

## Consequences

- The keystore backup is a step a human must do once, after the first production build, and its
  date is recorded in `infra/BACKUPS.md`. If the key leaks, there is no rotation: tell Users, and
  publish a new APK under a new key that each User installs after uninstalling.
- Over-the-air updates are not code-signed here (EAS Update code signing is a paid feature). Whoever
  controls the Expo account can push JavaScript to every installed app without the keystore, so
  that account needs a strong password and two-factor authentication.
- The production Android OAuth client names the EAS keystore's SHA-1 (`infra/SETUP.md`).
- The production `EXPO_PUBLIC_*` values live in `eas.json`, committed. They are public anyway (the
  APK carries them). `eas update` must not be run directly; `update:production` exists for that.
- Native changes need a new APK; JavaScript-only changes ship as updates. Whether a fingerprint
  computed on Windows matches the one EAS computes on Linux is checked on the first update.
- EAS with pnpm 12 and Node 26 on the workspace is unverified until the first EAS build.
- Free EAS has monthly build and update quotas. They are far above what this app uses; re-check
  them if that changes.
