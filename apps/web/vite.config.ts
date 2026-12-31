import { tanstackRouter } from '@tanstack/router-plugin/vite';

import { cloudflare } from '@cloudflare/vite-plugin';
import babel from '@rolldown/plugin-babel';
import { sentryVitePlugin } from '@sentry/vite-plugin';
import tailwindcss from '@tailwindcss/vite';
import react, { reactCompilerPreset } from '@vitejs/plugin-react';
import { loadEnv, type Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

import { parseEnv } from './src/libs/env-schema.ts';
import { securityHeaders } from './src/libs/security-headers.ts';
import { warnOfFailedUpload } from './src/libs/source-map-warning.ts';

/** Writes `_headers` beside the assets, from what this build calls and the page it ships. */
function headersFile(apiUrl: string, sentryDsn: string | undefined, uploadOrigin: string | undefined): Plugin {
  return {
    name: 'shelf:headers-file',
    apply: 'build',
    enforce: 'post',
    // The Worker's build has no page: it copies these headers from the assets instead.
    applyToEnvironment: (environment) => environment.name === 'client',
    generateBundle(_, bundle) {
      const page = bundle['index.html'];
      if (page?.type !== 'asset') this.error('no index.html to write _headers for');
      this.emitFile({ type: 'asset', fileName: '_headers', source: securityHeaders(apiUrl, String(page.source), sentryDsn, uploadOrigin) });
    },
  };
}

/**
 * Uploads this build's source maps to Sentry, then deletes them: hidden maps, so no script names
 * one, and none is served. Only with the upload token, which deploy.yml alone holds; a failed
 * upload only warns, and deploy.yml removes the maps it may leave.
 */
function sourceMapUpload(authToken: string) {
  return sentryVitePlugin({
    org: 'lmottet',
    project: 'shelf-web',
    authToken,
    telemetry: false,
    // Not injected: `init` is given it, and in the chunks it would rename every one at each deploy.
    release: { name: process.env['VITE_GIT_SHA'], setCommits: false, inject: false },
    // Written for the upload alone, and never left in `dist`.
    sourcemaps: { delete: true },
    errorHandler: warnOfFailedUpload,
  });
}

export default defineConfig(({ mode }) => {
  // Fail `vite` and `vite build` at once on a missing or bad VITE_API_URL, not later in the browser.
  // Tests get their own value below.
  const env = mode === 'test' ? undefined : parseEnv(loadEnv(mode, import.meta.dirname, 'VITE_'));

  const uploadToken = process.env['SENTRY_AUTH_TOKEN'];

  return {
    server: { port: 5173, strictPort: true },
    // The Worker's errors are read in Cloudflare's logs (ADR 0013): no source map of it is uploaded.
    environments: { ssr: { build: { sourcemap: false } } },
    preview: { port: 4173, strictPort: true },
    build: {
      sourcemap: uploadToken ? ('hidden' as const) : false,
      rolldownOptions: {
        output: {
          codeSplitting: {
            // Only modules on the initial path ($initial), so route-lazy code stays split by use. No
            // `maxSize`: splitting a group can cut a package's circular imports across two chunks.
            groups: [
              { name: 'react-vendor', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/, tags: ['$initial'], priority: 20 },
              { name: 'tanstack-vendor', test: /node_modules[\\/]@tanstack[\\/]/, tags: ['$initial'], priority: 15 },
              { name: 'i18n-vendor', test: /node_modules[\\/](i18next|react-i18next)[\\/]/, tags: ['$initial'], priority: 15 },
              { name: 'vendor', test: /node_modules[\\/]/, tags: ['$initial'], priority: 10 },
            ],
          },
        },
      },
    },
    plugins: [
      // Must come before react().
      tanstackRouter({ autoCodeSplitting: true, target: 'react', routeFileIgnorePattern: String.raw`\.(test|spec)\.tsx?$` }),
      react(),
      // Memoizes components and hooks: by hand, only what an effect depends on.
      babel({ presets: [reactCompilerPreset()] }),
      tailwindcss(),
      // Vitest runs the app in jsdom, not in the Workers runtime.
      mode !== 'test' && cloudflare({ types: { generate: false } }),
      env && headersFile(env.VITE_API_URL, env.VITE_SENTRY_DSN, env.VITE_IMAGE_UPLOAD_ORIGIN),
      env && uploadToken ? sourceMapUpload(uploadToken) : undefined,
    ],
    resolve: { tsconfigPaths: true },
    test: {
      environment: 'jsdom',
      // The first test to open a screen has it transformed, by Babel for React Compiler: over 5 s in CI.
      testTimeout: 15_000,
      setupFiles: ['./src/test/setup.ts'],
      // Vitest blanks CSS imports, even `?raw` ones; theme.test.ts reads the stylesheets' text.
      css: { include: [/\.css\?raw$/] },
      env: { VITE_API_URL: 'http://api.test' },
      clearMocks: true,
      restoreMocks: true,
    },
  };
});
