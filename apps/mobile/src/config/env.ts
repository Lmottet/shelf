import { z } from 'zod';

const required = (name: string) => z.string({ error: `${name} is required` }).min(1, `${name} is required`);

const schema = z.object({
  EXPO_PUBLIC_API_URL: required('EXPO_PUBLIC_API_URL').pipe(z.url('EXPO_PUBLIC_API_URL must be a URL')),
  // The Google *web* client ID: ID tokens are issued for it, and the API's GOOGLE_MOBILE_AUD holds the same value.
  EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: required('EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID'),
});

export interface AppEnv {
  /** The API's base URL, without a trailing slash. */
  apiUrl: string;
  googleWebClientId: string;
}

/** Validates the raw public variables; throws one error naming every missing or invalid variable. */
export function parseEnv(raw: Record<string, string | undefined>): AppEnv {
  // Empty strings (an unset line in .env) count as missing.
  const cleaned = Object.fromEntries(Object.entries(raw).filter(([, value]) => value !== undefined && value !== ''));
  const result = schema.safeParse(cleaned);
  if (!result.success) {
    const lines = result.error.issues.map((issue) => `  - ${issue.message}`);
    throw new Error(`Invalid app configuration. Copy .env.example to .env and fill it in:\n${lines.join('\n')}`);
  }
  return {
    apiUrl: result.data.EXPO_PUBLIC_API_URL.replace(/\/+$/, ''),
    googleWebClientId: result.data.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID,
  };
}

/** The Android emulator reaches the host machine at 10.0.2.2, not localhost. */
export function resolveApiUrl(url: string, os: string): string {
  if (os !== 'android') return url;
  const parsed = new URL(url);
  if (parsed.hostname !== 'localhost' && parsed.hostname !== '127.0.0.1') return url;
  parsed.hostname = '10.0.2.2';
  return parsed.toString().replace(/\/$/, '');
}
