import { z } from 'zod';

// The one set of rules for the public variables. app.config.ts runs them at build time for a
// production build (with `production`), and the app runs them at startup (src/libs/config/index.ts).
// Keep this module free of React Native imports: Node loads it through app.config.ts.

const required = (name: string) => z.string({ error: `${name} is required` }).min(1, `${name} is required`);

/** A web client ID, as Google issues it; rejects placeholders such as `REPLACE_ME.apps.googleusercontent.com`. */
const GOOGLE_WEB_CLIENT_ID = /^\d+-[a-z0-9]+\.apps\.googleusercontent\.com$/;

function schema({ production }: { production: boolean }) {
  const apiUrl = required('EXPO_PUBLIC_API_URL').pipe(z.url('EXPO_PUBLIC_API_URL must be a URL'));
  return z.object({
    EXPO_PUBLIC_API_URL: production ? apiUrl.refine((url) => url.startsWith('https://'), 'EXPO_PUBLIC_API_URL must be an https:// URL') : apiUrl,
    // The Google *web* client ID: ID tokens are issued for it, and the API's GOOGLE_MOBILE_AUD holds the same value.
    EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID: required('EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID').regex(
      GOOGLE_WEB_CLIENT_ID,
      'EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID must be the Google web client ID',
    ),
    // Error reports (ADR 0015): only a production build with one sends any.
    EXPO_PUBLIC_SENTRY_DSN: z.url({ protocol: /^https$/, error: 'EXPO_PUBLIC_SENTRY_DSN must be an https:// URL' }).optional(),
  });
}

export interface AppEnv {
  /** The API's base URL, without a trailing slash. */
  apiUrl: string;
  googleWebClientId: string;
  sentryDsn?: string;
}

type ParseResult = { ok: true; env: AppEnv } | { ok: false; problems: string[] };

function check(raw: Record<string, string | undefined>, production: boolean): ParseResult {
  // Empty strings (an unset line in .env) count as missing.
  const cleaned = Object.fromEntries(Object.entries(raw).filter(([, value]) => value !== undefined && value !== ''));
  const result = schema({ production }).safeParse(cleaned);
  if (!result.success) return { ok: false, problems: result.error.issues.map((issue) => issue.message) };
  return {
    ok: true,
    env: {
      apiUrl: result.data.EXPO_PUBLIC_API_URL.replace(/\/+$/, ''),
      googleWebClientId: result.data.EXPO_PUBLIC_GOOGLE_WEB_CLIENT_ID,
      sentryDsn: result.data.EXPO_PUBLIC_SENTRY_DSN,
    },
  };
}

/** Every missing or invalid variable, one message each; `production` also requires an https API. */
export function envProblems(raw: Record<string, string | undefined>, { production = false } = {}): string[] {
  const result = check(raw, production);
  return result.ok ? [] : result.problems;
}

/** Validates the raw public variables; throws one error naming every missing or invalid variable. */
export function parseEnv(raw: Record<string, string | undefined>): AppEnv {
  const result = check(raw, false);
  if (!result.ok) {
    const lines = result.problems.map((problem) => `  - ${problem}`);
    throw new Error(`Invalid app configuration. Copy .env.example to .env and fill it in:\n${lines.join('\n')}`);
  }
  return result.env;
}

/** The Android emulator reaches the host machine at 10.0.2.2, not localhost. */
export function resolveApiUrl(url: string, os: string): string {
  if (os !== 'android') return url;
  const parsed = new URL(url);
  if (parsed.hostname !== 'localhost' && parsed.hostname !== '127.0.0.1') return url;
  parsed.hostname = '10.0.2.2';
  return parsed.toString().replace(/\/$/, '');
}
