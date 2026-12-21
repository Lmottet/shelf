import type { ConfigContext, ExpoConfig } from 'expo/config';

/**
 * Two variants install side by side because each has its own package id and URL scheme.
 * Pick one at build time with APP_VARIANT (development | production); EAS profiles set it, and a
 * local `expo run:android` with no APP_VARIANT builds development. Changing it locally needs
 * `expo prebuild --clean`, since android/ is generated from this file.
 * Only development may use cleartext HTTP, so a production build can never ship with it.
 */
const VARIANTS = {
  development: { suffix: '.dev', nameSuffix: ' (Dev)', schemeSuffix: '-dev' },
  production: { suffix: '', nameSuffix: '', schemeSuffix: '' },
} as const;

type Variant = keyof typeof VARIANTS;

function resolveVariant(): Variant {
  const raw = process.env.APP_VARIANT ?? 'development';
  if (Object.hasOwn(VARIANTS, raw)) return raw as Variant;
  throw new Error(`APP_VARIANT must be one of ${Object.keys(VARIANTS).join(', ')} (got "${raw}")`);
}

/** The languages the app has strings for; Android 13+ lists them in the per-app language setting. */
const LANGUAGES = ['en', 'fr'];

const BASE_NAME = 'Shelf';
const BASE_SLUG = 'shelf';
const BASE_SCHEME = 'shelf';
const BASE_PACKAGE = 'dev.lmottet.shelf';

/**
 * The EAS project that builds and updates are published to. `eas init` cannot edit a dynamic
 * config: run it, then paste the id it prints here (README, "Releases"). Not a secret.
 */
const EAS_PROJECT_ID: string | undefined = undefined;

/**
 * A production build or update inlines EXPO_PUBLIC_* from eas.json's production profile (README,
 * "Releases"). Refuse to go on without them, so a release can never carry a local API URL or an
 * unset client ID. Development reads .env and checks it at startup instead (src/config/env.ts).
 */
function assertProductionPublicValues() {
  const problems: string[] = [];
  if (!process.env.EXPO_PUBLIC_API_URL?.startsWith('https://')) problems.push('EXPO_PUBLIC_API_URL must be an https:// URL');
  if (!/^\d+-[a-z0-9]+\.apps\.googleusercontent\.com$/.test(process.env.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID ?? '')) {
    problems.push('EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID must be the Google web client ID');
  }
  if (problems.length > 0) throw new Error(`Production config: ${problems.join('; ')} (set in eas.json).`);
}

export default ({ config }: ConfigContext): ExpoConfig => {
  const variant = resolveVariant();
  if (variant === 'production') assertProductionPublicValues();
  const v = VARIANTS[variant];
  const allowCleartext = variant === 'development';

  return {
    ...config,
    name: `${BASE_NAME}${v.nameSuffix}`,
    slug: BASE_SLUG,
    scheme: `${BASE_SCHEME}${v.schemeSuffix}`,
    version: '0.1.0',
    orientation: 'portrait',
    userInterfaceStyle: 'automatic',
    // Android only for now; the iOS block stays written so an iOS build needs no redesign.
    ios: {
      bundleIdentifier: `${BASE_PACKAGE}${v.suffix}`,
      supportsTablet: false,
      infoPlist: {
        ITSAppUsesNonExemptEncryption: false,
        // Lets the simulator reach the API over http://localhost. Absent elsewhere, so ATS stays fully enforced.
        ...(allowCleartext && { NSAppTransportSecurity: { NSAllowsLocalNetworking: true } }),
      },
    },
    android: {
      package: `${BASE_PACKAGE}${v.suffix}`,
    },
    // Over-the-air updates: production only, on the channel its EAS build profile sets (eas.json).
    // An update reaches only APKs whose native code has the same fingerprint (ADR 0003).
    runtimeVersion: { policy: 'fingerprint' },
    updates:
      variant === 'production'
        ? { enabled: true, url: EAS_PROJECT_ID && `https://u.expo.dev/${EAS_PROJECT_ID}` }
        : { enabled: false },
    plugins: [
      'expo-router',
      ['expo-localization', { supportedLocales: LANGUAGES }],
      ['expo-build-properties', { android: { usesCleartextTraffic: allowCleartext } }],
      // Keeps the Session token out of Android Auto Backup: restored onto another phone, it could not be decrypted.
      'expo-secure-store',
    ],
    experiments: { typedRoutes: true },
    extra: { variant, eas: { projectId: EAS_PROJECT_ID } },
  };
};
