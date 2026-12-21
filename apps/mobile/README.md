# Shelf mobile app

Expo (SDK 58) app, Android only for now. Conventions for agents: `AGENTS.md`, "Mobile app".

## Variants

Chosen at build time with `APP_VARIANT` (default `development`):

| Variant     | Name        | Package                 | Scheme      | Cleartext HTTP |
| ----------- | ----------- | ----------------------- | ----------- | -------------- |
| development | Shelf (Dev) | `dev.lmottet.shelf.dev` | `shelf-dev` | allowed        |
| production  | Shelf       | `dev.lmottet.shelf`     | `shelf`     | blocked        |

Both install side by side. `android/` is generated from `app.config.ts`, so switching variants
locally needs `pnpm exec expo prebuild --clean`.

## Configuration

Copy `.env.example` to `.env`. The app refuses to start, naming the variable, when one is
missing or invalid. `EXPO_PUBLIC_*` values are inlined into the bundle: no secrets.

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

There is no Expo Go: the app runs in its own development client, rebuilt only when native
dependencies or `app.config.ts` change. JavaScript reloads through Metro.

```sh
pnpm --filter @shelf/mobile android   # prebuild, build, install on the emulator or phone, start Metro
pnpm --filter @shelf/mobile start     # Metro only, for an installed development client
```

Without a device attached, build the APK alone:

```sh
cd apps/mobile/android
./gradlew app:assembleDebug   # APK in app/build/outputs/apk/debug/
```

If Gradle or CMake fail with path-length errors, build from a short drive letter:
`subst S: <repo root>`, then build from `S:\apps\mobile`.

## Checks

```sh
pnpm --filter @shelf/mobile typecheck   # starts Metro briefly to generate the typed-routes types
pnpm --filter @shelf/mobile lint
pnpm --filter @shelf/mobile test
pnpm --filter @shelf/mobile run doctor
```
