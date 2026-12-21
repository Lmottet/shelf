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

Google sign-in needs an Android OAuth client matching the build's package and signing key
(`infra/SETUP.md`, Google Cloud). On Android the library autolinks and needs no config plugin: its
plugin only sets up Firebase or the iOS URL scheme, neither used here.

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

## Checks

```sh
pnpm --filter @shelf/mobile typecheck   # starts Metro briefly to generate the typed-routes types
pnpm --filter @shelf/mobile lint
pnpm --filter @shelf/mobile test
pnpm --filter @shelf/mobile run doctor
```
