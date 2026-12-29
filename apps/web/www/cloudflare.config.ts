import { defineConfig } from 'cf/config';

/** `www.hexbound.page`, which only redirects (src/worker/www.ts, infra/SETUP.md "Web app"). */
export default defineConfig({
  worker: {
    name: 'shelf-www',
    compatibilityDate: '2026-12-22',
    entrypoint: '../src/worker/www.ts',
    domains: ['www.hexbound.page'],
    workersDev: false,
    previewUrls: false,
  },
});
