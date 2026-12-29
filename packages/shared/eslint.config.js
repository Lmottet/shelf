// The repo's shared rules (eslint.rules.mjs), plus the guards that keep this package platform-neutral.
import eslint from '@eslint/js';
import prettier from 'eslint-config-prettier/flat';
import sonarjs from 'eslint-plugin-sonarjs';
import unicorn from 'eslint-plugin-unicorn';
import { defineConfig, globalIgnores } from 'eslint/config';
import tseslint from 'typescript-eslint';

import { styleRules, typescriptRules } from '../../eslint.rules.mjs';

// The package runs in browsers (web) and React Native (mobile), so it must not reach for
// anything only one of them has. The tsconfig leaves the DOM lib out, so the compiler rejects
// these too; this rule says why, and still holds if a dependency ever declares one of them.
const platformGlobals = [
  'window',
  'document',
  'navigator',
  'location',
  'history',
  'localStorage',
  'sessionStorage',
  'fetch',
  'XMLHttpRequest',
  'HTMLElement',
  'Element',
  'Event',
  'CustomEvent',
  'alert',
].map((name) => ({ name, message: '@shelf/shared is platform-neutral: inject it from the app instead.' }));

const platformImports = [
  { group: ['react', 'react-*', 'react/*', '@tanstack/react-*'], message: '@shelf/shared imports no React.' },
  { group: ['vite', 'vite/*', 'expo', 'expo-*'], message: '@shelf/shared imports no bundler or platform code.' },
];

export default defineConfig([
  globalIgnores(['node_modules/**']),

  eslint.configs.recommended,
  unicorn.configs.recommended,
  sonarjs.configs.recommended,
  ...tseslint.configs.strictTypeChecked,
  ...tseslint.configs.stylisticTypeChecked,

  {
    files: ['**/*.ts'],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      ...typescriptRules,
      ...styleRules,
      'unicorn/filename-case': ['error', { case: 'kebabCase' }],

      'no-restricted-globals': ['error', ...platformGlobals],
      'no-restricted-imports': [
        'error',
        {
          // The contract's client (and its fetch glue) belongs to the apps: this package only knows its types.
          paths: [
            { name: '@shelf/contract', message: 'Import types from @shelf/contract/model; calling the API is the app’s job.' },
            { name: 'zod', message: 'Import from zod/mini: the web app’s first load carries it.' },
          ],
          patterns: platformImports,
        },
      ],
    },
  },

  // Configs: plain Node, outside the TypeScript project.
  { files: ['**/*.{js,mjs}', '*.config.ts'], extends: [tseslint.configs.disableTypeChecked], rules: styleRules },

  {
    files: ['**/*.test.ts'],
    rules: {
      // Escapes such as \u{85} are the test data itself.
      'unicorn/no-magic-escape-sequences': 'off',
      // Tests hold unwrap to the real generated responses.
      'no-restricted-imports': ['error', { patterns: platformImports }],
    },
  },

  prettier,
]);
