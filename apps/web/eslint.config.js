// The template's rules (fullstack apps/web): the repo's shared rules (eslint.rules.mjs) plus React, Query and Router.
import queryPlugin from '@tanstack/eslint-plugin-query';
import routerPlugin from '@tanstack/eslint-plugin-router';

import eslintReact from '@eslint-react/eslint-plugin';
import eslint from '@eslint/js';
import prettier from 'eslint-config-prettier/flat';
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
const layers = (files, forbidden) => ({
  files,
  ignores: ['**/*.test.{ts,tsx}'],
  rules: {
    'no-restricted-imports': [
      'error',
      {
        paths: [classicZod],
        patterns: [...forbidden, noTests, noWiring].map((ban) => (Array.isArray(ban) ? { regex: ban[0], message: ban[1] } : ban)),
      },
    ],
    // `no-restricted-imports` does not see `import()`. This replaces the shared setting of the rule, so it repeats it.
    'no-restricted-syntax': [
      ...typescriptRules['no-restricted-syntax'],
      { selector: 'ImportExpression', message: 'Import statically: the router splits the code, and the folder rules cannot see import().' },
    ],
  },
});

/** One import of the full `zod` brings all of it back into the first load. */
const classicZod = { name: 'zod', message: 'Import from zod/mini.' };
/** A path that climbs out of its folder: `../`, or `./../`. */
const up = String.raw`(\./)?\.\.`;
/** A folder of `src`, by its alias or by a relative path that climbs to it. */
const into = (folder) => String.raw`^(@|${up}(/\.\.)*)/${folder}/`;
const noRoutes = [into('routes'), 'Only the router reads the routes.'];
const noFeatures = [into('features'), 'Nothing below features imports one.'];
const noDomain = [into('domain'), 'Capabilities, components, libs and utils know no business entity.'];
const noCapabilities = [into('capabilities'), 'Only features and routes compose capabilities.'];
const noComponents = [into('components'), 'Domain and libs draw nothing.'];
const noLibs = [into('libs'), 'Utils import nothing from the app.'];
const noTests = [into('test'), 'Only tests use the test harness.'];
/** The files at the root of `src` wire the app together: only their types go further. */
const noWiring = {
  regex: String.raw`^(@|${up}(/\.\.)*)/(App|Main|router|routeTree\.gen)$`,
  allowTypeImports: true,
  message: 'Nothing imports the files that wire the app.',
};
/** A feature is itself and those others share: `edition-fields`, `library-item`, `meeting-view`, `post-view`, `reference-picker`, `shelves` and `stats-view`. */
const otherFeatures = [
  '^@/features/(?!(edition-fields|library-item|meeting-view|post-view|reference-picker|shelves|stats-view)/)',
  'Features do not import each other. A shared one is named in this rule.',
];
/** Domain calls the API, and libs for the Session and reachability. */
const noApiCalls = { regex: '^@shelf/contract$', allowTypeImports: true, message: 'API calls live in domain/ and libs/.' };
const leavesFeature = 'A relative path leaves the feature: import from @/.';

export default defineConfig([
  globalIgnores(['.cloudflare/**', 'dist/**', 'node_modules/**', 'src/routeTree.gen.ts']),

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

  // The build's own scripts and configs: plain Node, outside the TypeScript project.
  {
    files: ['**/*.{js,mjs}'],
    extends: [tseslint.configs.disableTypeChecked],
    languageOptions: { globals: { console: 'readonly', process: 'readonly' } },
    rules: {
      ...styleRules,
      'unicorn/import-style': 'off', // named imports from node:path, as elsewhere
      'unicorn/no-process-exit': 'off', // a script's exit code is its answer
    },
  },
  // A Vite plugin reports through `this`.
  { files: ['vite.config.ts'], rules: { 'unicorn/no-this-outside-of-class': 'off' } },

  layers(['src/routes/**/*.{ts,tsx}'], [noApiCalls]),
  layers(['src/worker/**/*.{ts,tsx}'], [noRoutes, noApiCalls]),
  layers(['src/features/*/*.{ts,tsx}'], [noRoutes, otherFeatures, [`^${up}/`, leavesFeature], noApiCalls]),
  layers(['src/features/*/*/**/*.{ts,tsx}'], [noRoutes, otherFeatures, [String.raw`^${up}/\.\./`, leavesFeature], noApiCalls]),
  layers(['src/domain/**/*.{ts,tsx}'], [noRoutes, noFeatures, noCapabilities, noComponents]),
  layers(['src/capabilities/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noApiCalls]),
  layers(['src/components/**/*.{ts,tsx}', 'src/hooks/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noCapabilities, noApiCalls]),
  layers(['src/libs/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noCapabilities, noComponents]),
  layers(['src/utils/**/*.{ts,tsx}'], [noRoutes, noFeatures, noDomain, noCapabilities, noComponents, noLibs, noApiCalls]),

  prettier,
]);
