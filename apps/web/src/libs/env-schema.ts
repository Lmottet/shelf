import { z } from 'zod/mini';

// No `import.meta.env` here: vite.config.ts runs this in Node to stop `vite` and `vite build`
// early, and src/libs/env.ts runs it in the browser.

const emptyAsUnset = z.transform((dsn) => (dsn === '' ? undefined : dsn));
const httpsUrl = z.url({ protocol: /^https$/, error: 'must be an https URL' });

const envSchema = z.object({
  VITE_API_URL: z.pipe(
    z.url({ protocol: /^https?$/, error: 'must be an http(s) URL, e.g. http://localhost:8080' }),
    // The contract appends paths that start with `/`.
    z.transform((url) => (url.endsWith('/') ? url.slice(0, -1) : url)),
  ),
  // Error reports: only a production build with one sends any. A variable unset in CI arrives empty.
  VITE_SENTRY_DSN: z.pipe(emptyAsUnset, z.optional(httpsUrl)),
  // Where image uploads go. Without it, the built app's policy lets none leave.
  VITE_IMAGE_UPLOAD_ORIGIN: z.pipe(emptyAsUnset, z.optional(httpsUrl)),
  // The commit this build is made from: the release its reports name.
  VITE_GIT_SHA: z.optional(z.string({ error: 'must be text' })),
});

export type Env = z.infer<typeof envSchema>;

/** Validates the web app's environment, throwing one readable error that names every bad variable. */
export function parseEnv(raw: Record<string, unknown>): Env {
  const result = envSchema.safeParse(raw);
  if (result.success) return result.data;
  throw new Error(`Invalid apps/web environment:\n${z.prettifyError(result.error)}\nSet it in apps/web/.env.local (see apps/web/.env.example).`);
}
