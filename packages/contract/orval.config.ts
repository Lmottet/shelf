import { defineConfig } from 'orval';

export default defineConfig({
  api: {
    input: '../../openapi.json',
    output: {
      target: 'src/generated/api.ts',
      schemas: 'src/generated/model',
      client: 'fetch',
      mode: 'single',
      clean: true,
      override: {
        mutator: { path: './src/ky-mutator.ts', name: 'kyFetch' },
      },
    },
  },
});
