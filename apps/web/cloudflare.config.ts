import { defineConfig } from 'cf/config';

/**
 * The web app as static assets on Cloudflare Workers (docs/adr/0009, infra/SETUP.md "Web app").
 * `deploy.yml` builds and runs `cf deploy --prebuilt` here.
 */
export default defineConfig({
  worker: {
    name: 'shelf-web',
    compatibilityDate: '2026-12-22',
    // Every unknown path answers index.html, so the router handles deep links and reloads.
    assets: { notFoundHandling: 'single-page-application' },
    // The bare domain: same site as `api.`, which the Session cookie needs.
    domains: ['hexbound.page'],
    workersDev: false,
    previewUrls: false,
  },
});
