import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    // Vitest blanks CSS imports by default, even `?raw` ones; tokens.test.ts reads tokens.css.
    css: { include: [/tokens\.css/] },
  },
});
