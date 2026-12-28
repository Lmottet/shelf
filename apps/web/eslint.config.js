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

/**
 * Who may import whom: routes → features → domain → libs → utils; features also use capabilities and
 * components, which use libs, components and hooks only. Every folder's block holds its whole list:
 * a later `no-restricted-imports` replaces an earlier one.
 */
const layers = (files, forbidden, more = []) => ({
  files,
  ignores: ['**/*.test.{ts,tsx}'],
  rules: {
    'no-restricted-imports': ['error', { patterns: [...forbidden.map(([regex, message]) => ({ regex, message })), ...more] }],
  },
});

/** A folder of `src`, by its alias or by a relative path that climbs to it. */
const into = (folder) => String.raw`^(@|\.\.(/\.\.)*)/${folder}/`;
const noRoutes = [into('routes'), 'Only the router reads the routes.'];
const noFeatures = [into('features'), 'Nothing below features imports one.'];
const noDomain = [into('domain'), 'Capabilities, components, libs and utils know no business entity.'];
const noCapabilities = [into('capabilities'), 'Only features and routes compose capabilities.'];
const noComponents = [into('components'), 'Domain and libs draw nothing.'];
/** A feature is itself and `library-item`, the one feature others share. */
const otherFeatures = ['^@/features/(?!library-item/)', 'Features do not import each other. A shared one is named in this rule.'];
const noApiCalls = { regex: '^@shelf/contract$', allowTypeImports: true, message: 'Features hold no API code: it lives in domain/.' };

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

  layers(['src/features/*/*.{ts,tsx}'], [noRoutes, otherFeatures, ['^\\.\\./', 'A relative path leaves the feature: import from @/.']], [noApiCalls]),
  layers(
    ['src/features/*/*/**/*.{ts,tsx}'],
    [noRoutes, otherFeatures, ['^\\.\\./\\.\\./', 'A relative path leaves the feature: import from @/.']],
    [noApiCalls],
  ),
  layers(['src/domain/**/*.ts'], [noRoutes, noFeatures, noCapabilities, noComponents]),
  layers(['src/capabilities/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain]),
  layers(['src/components/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noCapabilities]),
  layers(['src/libs/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noCapabilities, noComponents]),
  // Gathers every feature's strings, and the frame's, into i18next.
  layers(['src/libs/i18n.ts'], [noRoutes, noDomain, noCapabilities]),
  layers(['src/utils/**/*.ts'], [noRoutes, noFeatures, noDomain, noCapabilities, noComponents, [into('libs'), 'Utils import nothing from the app.']]),

  prettier,
]);
