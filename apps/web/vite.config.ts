import { tanstackRouter } from '@tanstack/router-plugin/vite';

import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { loadEnv } from 'vite';
import { defineConfig } from 'vitest/config';

import { parseEnv } from './src/lib/env-schema.ts';

export default defineConfig(({ mode }) => {
  // Fail `vite` and `vite build` at once on a missing or bad VITE_API_URL, not later in the browser.
  // Tests get their own value below.
  if (mode !== 'test') parseEnv(loadEnv(mode, import.meta.dirname, 'VITE_'));

  return {
    server: { port: 5173, strictPort: true },
    preview: { port: 4173, strictPort: true },
    build: {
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
      tailwindcss(),
    ],
    resolve: { tsconfigPaths: true },
    test: {
      environment: 'jsdom',
      setupFiles: ['./src/test/setup.ts'],
      // Vitest blanks CSS imports, even `?raw` ones; theme.test.ts reads the stylesheets' text.
      css: { include: [/\.css\?raw$/] },
      env: { VITE_API_URL: 'http://api.test' },
      clearMocks: true,
      restoreMocks: true,
    },
  };
});
