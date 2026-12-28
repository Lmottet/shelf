// The template's rules (fullstack apps/web): the repo's shared rules (eslint.rules.mjs) plus React, Query and Router.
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

import { styleRules, typescriptRules } from '../../eslint.rules.mjs';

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
      ...typescriptRules,
      ...styleRules,
      '@typescript-eslint/only-throw-error': [
        'error',
        {
          allow: [
            { from: 'package', package: '@tanstack/router-core', name: 'Redirect' },
            { from: 'package', package: '@tanstack/router-core', name: 'NotFoundError' },
          ],
        },
      ],
      '@typescript-eslint/no-misused-promises': ['error', { checksVoidReturn: false }],

      'unicorn/filename-case': 'off', // per extension below
      'unicorn/no-top-level-side-effects': 'off', // app entry and libs/api.ts configure on import
      'sonarjs/function-return-type': 'warn',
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
