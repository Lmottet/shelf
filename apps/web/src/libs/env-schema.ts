import { z } from 'zod';

// No `import.meta.env` here: vite.config.ts runs this in Node to stop `vite` and `vite build`
// early, and src/libs/env.ts runs it in the browser.

const envSchema = z.object({
  VITE_API_URL: z
    .url({ protocol: /^https?$/, error: 'must be an http(s) URL, e.g. http://localhost:8080' })
    // The contract appends paths that start with `/`.
    .transform((url) => (url.endsWith('/') ? url.slice(0, -1) : url)),
  // Error reports: only a production build with one sends any. A variable unset in CI arrives empty.
  VITE_SENTRY_DSN: z.preprocess((dsn) => (dsn === '' ? undefined : dsn), z.url({ protocol: /^https$/ }).optional()),
  // The commit this build is made from: the release its reports name.
  VITE_GIT_SHA: z.string().optional(),
});

export type Env = z.infer<typeof envSchema>;

/** Validates the web app's environment, throwing one readable error that names every bad variable. */
export function parseEnv(raw: Record<string, unknown>): Env {
  const result = envSchema.safeParse(raw);
  if (result.success) return result.data;
  throw new Error(`Invalid apps/web environment:\n${z.prettifyError(result.error)}\nSet it in apps/web/.env.local (see apps/web/.env.example).`);
}
