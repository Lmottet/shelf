import type { ConfigContext, ExpoConfig } from 'expo/config';

import { envProblems } from './src/libs/config/env.ts';

/**
 * Two variants install side by side because each has its own package id and URL scheme.
 * Pick one at build time with APP_VARIANT (development | production); EAS profiles set it, and a
 * local `expo run:android` with no APP_VARIANT builds development. Changing it locally needs
 * `expo prebuild --clean`, since android/ is generated from this file.
 *
 * - `cleartext`: plain HTTP to a local API. Development only, so a production build can never ship with it.
 * - `updates`: over-the-air updates. Production only; development reloads from Metro.
 * - `checkPublicValues`: refuse to build without valid EXPO_PUBLIC_* values (see below).
 * - `sourceMaps`: a release build uploads its source maps to Sentry, and fails without the
 *   SENTRY_AUTH_TOKEN environment variable. Never put the token, or anything that depends on it, in
 *   this config: it would change the fingerprint (ADR 0003).
 */
const VARIANTS = {
  development: {
    suffix: '.dev',
    nameSuffix: ' (Dev)',
    schemeSuffix: '-dev',
    cleartext: true,
    updates: false,
    checkPublicValues: false,
    sourceMaps: false,
  },
  production: { suffix: '', nameSuffix: '', schemeSuffix: '', cleartext: false, updates: true, checkPublicValues: true, sourceMaps: true },
} as const;

type Variant = keyof typeof VARIANTS;

function resolveVariant(): Variant {
  const raw = process.env.APP_VARIANT ?? 'development';
  if (Object.hasOwn(VARIANTS, raw)) return raw as Variant;
  throw new Error(`APP_VARIANT must be one of ${Object.keys(VARIANTS).join(', ')} (got "${raw}")`);
}

/** The languages the app has strings for; Android 13+ lists them in the per-app language setting. */
const LANGUAGES = ['en', 'fr'];

const BASE_NAME = 'Hexbound';
const BASE_SLUG = 'shelf';
const BASE_SCHEME = 'shelf';
const BASE_PACKAGE = 'dev.lmottet.shelf';

/**
 * The EAS project that builds and updates are published to. `eas init` cannot edit a dynamic
 * config: run it, then paste the id it prints here (README, "Releases"). Not a secret.
 */
const EAS_PROJECT_ID = 'b3651d2a-4197-46e0-b453-b0e875cff60d' as string | undefined;

/**
 * A production build or update inlines EXPO_PUBLIC_* from eas.json's production profile (README,
 * "Releases"). Refuse to go on without them, so a release can never carry a local API URL or an
 * unset client ID. The rules are the app's own startup check (src/libs/config/env.ts), plus https.
 * Development reads .env and is checked at startup instead, so a build needs no .env.
 */
function assertProductionPublicValues() {
  const problems = envProblems(
    {
      EXPO_PUBLIC_API_URL: process.env.EXPO_PUBLIC_API_URL,
      EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: process.env.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID,
      EXPO_PUBLIC_SENTRY_DSN: process.env.EXPO_PUBLIC_SENTRY_DSN,
    },
    { production: true },
  );
  if (problems.length > 0) throw new Error(`Production config: ${problems.join('; ')} (set in eas.json).`);
}

export default ({ config }: ConfigContext): ExpoConfig => {
  const variant = resolveVariant();
  const flavour = VARIANTS[variant];
  if (flavour.checkPublicValues) assertProductionPublicValues();

  return {
    ...config,
    name: `${BASE_NAME}${flavour.nameSuffix}`,
    slug: BASE_SLUG,
    scheme: `${BASE_SCHEME}${flavour.schemeSuffix}`,
    version: '0.1.0',
    orientation: 'portrait',
    userInterfaceStyle: 'automatic',
    // Proxy's eyes, as on the web (apps/web/public/favicon.svg).
    icon: './assets/icon.png',
    // Android only for now; the iOS block stays written so an iOS build needs no redesign.
    ios: {
      bundleIdentifier: `${BASE_PACKAGE}${flavour.suffix}`,
      supportsTablet: false,
      infoPlist: {
        ITSAppUsesNonExemptEncryption: false,
        // Lets the simulator reach the API over http://localhost. Absent elsewhere, so ATS stays fully enforced.
        ...(flavour.cleartext && { NSAppTransportSecurity: { NSAllowsLocalNetworking: true } }),
      },
    },
    android: {
      package: `${BASE_PACKAGE}${flavour.suffix}`,
      adaptiveIcon: {
        foregroundImage: './assets/adaptive-foreground.png',
        monochromeImage: './assets/adaptive-monochrome.png',
        backgroundColor: '#1c1613',
      },
    },
    // Over-the-air updates: production only, on the channel its EAS build profile sets (eas.json).
    // An update reaches only APKs whose native code has the same fingerprint (ADR 0003).
    runtimeVersion: { policy: 'fingerprint' },
    updates: flavour.updates ? { enabled: true, url: EAS_PROJECT_ID && `https://u.expo.dev/${EAS_PROJECT_ID}` } : { enabled: false },
    plugins: [
      'expo-router',
      ['expo-localization', { supportedLocales: LANGUAGES }],
      ['expo-build-properties', { android: { usesCleartextTraffic: flavour.cleartext } }],
      // Keeps the Session token out of Android Auto Backup: restored onto another phone, it could not be decrypted.
      'expo-secure-store',
      ...(flavour.sourceMaps ? [['@sentry/react-native/expo', { organization: 'lmottet', project: 'shelf-mobile' }] as [string, object]] : []),
    ],
    experiments: { typedRoutes: true },
    extra: { variant, eas: { projectId: EAS_PROJECT_ID } },
  };
};
