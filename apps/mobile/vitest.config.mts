import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
  },
  test: {
    environment: 'node',
    // Vitest blanks CSS imports, even `?raw` ones; theme.test.ts reads the stylesheets' text.
    css: { include: [/\.css\?raw$/] },
    include: ['src/**/*.test.ts', 'scripts/**/*.test.ts'],
  },
});
