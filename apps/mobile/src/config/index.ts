import { Platform } from 'react-native';

import { parseEnv, resolveApiUrl } from './env';

// Expo inlines EXPO_PUBLIC_* only for static `process.env.NAME` reads, so each is spelled out.
// Importing this module from the root layout makes a bad configuration fail at startup.
// Never import it from a module Vitest loads: it pulls in react-native.
const parsed = parseEnv({
  EXPO_PUBLIC_API_URL: process.env.EXPO_PUBLIC_API_URL,
  EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: process.env.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID,
  EXPO_PUBLIC_SENTRY_DSN: process.env.EXPO_PUBLIC_SENTRY_DSN,
});

export const env = { ...parsed, apiUrl: resolveApiUrl(parsed.apiUrl, Platform.OS) };
