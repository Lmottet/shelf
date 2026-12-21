// Self-contained on purpose: the template's rules minus React, Query and Router plugins,
// since this package is platform-neutral TypeScript. apps/web extends these rules with its own.
import eslint from '@eslint/js';
import prettier from 'eslint-plugin-prettier/recommended';
import sonarjs from 'eslint-plugin-sonarjs';
import unicorn from 'eslint-plugin-unicorn';
import { defineConfig, globalIgnores } from 'eslint/config';
import tseslint from 'typescript-eslint';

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

export default defineConfig([
  globalIgnores(['node_modules/**', 'scripts/**', '*.config.*']),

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
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/no-floating-promises': ['error', { ignoreVoid: true }],
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
      '@typescript-eslint/switch-exhaustiveness-check': 'error',
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', ignoreRestSiblings: true }], // rest siblings: dropping a key by destructuring

      'unicorn/filename-case': ['error', { case: 'kebabCase' }],
      'unicorn/no-null': 'off', // the API sends null
      'unicorn/no-array-reduce': 'off',
      'unicorn/switch-case-braces': 'off',
      'unicorn/number-literal-case': 'off',
      'unicorn/prevent-abbreviations': 'off',
      'unicorn/name-replacements': 'off',
      'unicorn/single-line-block-comment-style': 'off',
      'unicorn/no-asterisk-prefix-in-documentation-comments': 'off', // conventional JSDoc
      // Fights @typescript-eslint/no-misused-spread on strings; `Array.from(text)` reads as "code points, on purpose".
      'unicorn/prefer-spread': 'off',

      'sonarjs/todo-tag': 'warn',
      'sonarjs/no-commented-code': 'warn',

      'no-restricted-globals': ['error', ...platformGlobals],
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            { group: ['react', 'react-*', 'react/*', '@tanstack/react-*'], message: '@shelf/shared imports no React.' },
            { group: ['vite', 'vite/*', 'expo', 'expo-*'], message: '@shelf/shared imports no bundler or platform code.' },
          ],
        },
      ],
      'no-restricted-syntax': ['error', { selector: 'TSEnumDeclaration', message: 'Prefer union types or `as const`.' }],
    },
  },

  {
    files: ['**/*.test.ts'],
    rules: {
      // Escapes such as \u{85} are the test data itself.
      'unicorn/no-magic-escape-sequences': 'off',
    },
  },

  prettier,
]);
