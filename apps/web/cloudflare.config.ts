import { bindings, defineConfig } from 'cf/config';

/**
 * The web app on Cloudflare Workers (docs/adr/0009 and 0013, infra/SETUP.md "Web app"): static
 * assets, and a small Worker for the public blog. `deploy.yml` builds and runs `cf deploy --prebuilt`.
 */
export default defineConfig({
  worker: {
    name: 'shelf-web',
    compatibilityDate: '2026-12-22',
    entrypoint: './src/worker/index.ts',
    env: {
      ASSETS: bindings.assets(),
      // One reader's blog pages that are not already cached. The namespace is any number no other
      // rate limiter of the account uses.
      READS: bindings.rateLimit({ namespace: '1001', simple: { limit: 60, period: 60 } }),
    },
    assets: {
      // Every unknown path answers index.html, so the router handles deep links and reloads.
      notFoundHandling: 'single-page-application',
      // Every other path is a static file that never runs the Worker.
      runWorkerFirst: ['/', '/blog', '/blog/*', '/assets/*'],
    },
    // Pages are kept as their `Cache-Control` says.
    cache: { enabled: true },
    // Where an error of the Worker's is read (ADR 0013): it reports nothing to Sentry. Only what it
    // writes itself is kept, not a line per request with the reader's details.
    observability: { enabled: true, logs: { enabled: true, invocationLogs: false } },
    // The bare domain: same site as `api.`, which the Session cookie needs.
    domains: ['hexbound.page'],
    workersDev: false,
    previewUrls: false,
  },
});
