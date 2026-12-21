// The template's rules (fullstack apps/web), on the same base as packages/shared's config.
import queryPlugin from '@tanstack/eslint-plugin-query';
import routerPlugin from '@tanstack/eslint-plugin-router';

import eslintReact from '@eslint-react/eslint-plugin';
import eslint from '@eslint/js';
import prettier from 'eslint-plugin-prettier/recommended';
import reactHooks from 'eslint-plugin-react-hooks';
import sonarjs from 'eslint-plugin-sonarjs';
import unicorn from 'eslint-plugin-unicorn';
import { defineConfig, globalIgnores } from 'eslint/config';
import tseslint from 'typescript-eslint';

export default defineConfig([
  globalIgnores(['dist/**', 'node_modules/**', 'scripts/**', '*.config.*', 'src/routeTree.gen.ts']),

  eslint.configs.recommended,
  reactHooks.configs.flat.recommended,
  unicorn.configs.recommended,
  sonarjs.configs.recommended,

  ...queryPlugin.configs['flat/recommended'],
  ...routerPlugin.configs['flat/recommended'],

  ...tseslint.configs.strictTypeChecked,
  ...tseslint.configs.stylisticTypeChecked,

  {
    files: ['**/*.{ts,tsx}'],
    extends: [
      eslintReact.configs['recommended-type-checked'],
      // eslint-plugin-react-hooks stays the source of truth for hooks rules.
      eslintReact.configs['disable-conflict-eslint-plugin-react-hooks'],
    ],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      '@typescript-eslint/only-throw-error': [
        'error',
        {
          allow: [
            { from: 'package', package: '@tanstack/router-core', name: 'Redirect' },
            { from: 'package', package: '@tanstack/router-core', name: 'NotFoundError' },
          ],
        },
      ],
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/no-misused-promises': ['error', { checksVoidReturn: false }],
      '@typescript-eslint/no-floating-promises': ['error', { ignoreVoid: true }],
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
      '@typescript-eslint/switch-exhaustiveness-check': 'error',
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', ignoreRestSiblings: true }],

      'unicorn/filename-case': 'off', // per extension below
      'unicorn/no-null': 'off', // the API sends null
      'unicorn/no-array-reduce': 'off',
      'unicorn/switch-case-braces': 'off',
      'unicorn/number-literal-case': 'off',
      'unicorn/prevent-abbreviations': 'off',
      'unicorn/name-replacements': 'off',
      'unicorn/single-line-block-comment-style': 'off',
      'unicorn/no-asterisk-prefix-in-documentation-comments': 'off', // conventional JSDoc
      'unicorn/prefer-spread': 'off', // fights @typescript-eslint/no-misused-spread on strings
      'unicorn/no-top-level-side-effects': 'off', // app entry and lib/api.ts configure on import

      'sonarjs/todo-tag': 'warn',
      'sonarjs/no-commented-code': 'warn',
      'sonarjs/function-return-type': 'warn',

      'no-restricted-syntax': ['error', { selector: 'TSEnumDeclaration', message: 'Prefer union types or `as const`.' }],
    },
  },

  // Filenames: kebab-case .ts, PascalCase .tsx components; routes follow TanStack's file routes,
  // shadcn components keep shadcn's names, and the test harness is plain modules.
  {
    files: ['**/*.ts'],
    rules: { 'unicorn/filename-case': ['error', { case: 'kebabCase', checkDirectories: false, ignore: [/^use[A-Z]/] }] },
  },
  {
    files: ['**/*.tsx'],
    ignores: ['src/routes/**', 'src/components/ui/**', 'src/test/**'],
    rules: { 'unicorn/filename-case': ['error', { case: 'pascalCase', checkDirectories: false, ignore: [/^use[A-Z]/] }] },
  },
  {
    files: ['src/components/ui/**/*.tsx', 'src/test/**/*.tsx'],
    rules: { 'unicorn/filename-case': ['error', { case: 'kebabCase', checkDirectories: false }] },
  },

  prettier,
]);
