const { defineConfig, globalIgnores } = require('eslint/config');
const expoConfig = require('eslint-config-expo/flat');
const prettierRecommended = require('eslint-plugin-prettier/recommended');
const query = require('@tanstack/eslint-plugin-query');
const tseslint = require('typescript-eslint');

// Node loads the root's ES module synchronously (require of ESM).
const { typescriptRules } = require('../../eslint.rules.mjs');

// Expo's config, with typescript-eslint's type-aware rules and the repo's shared TypeScript rules
// on top. Prettier settings come from the repo root's .prettierrc.mjs.
module.exports = defineConfig([
  globalIgnores(['dist/*', '.expo/*', 'android/*', 'ios/*', 'expo-env.d.ts', 'uniwind-types.d.ts']),
  expoConfig,
  ...query.configs['flat/recommended'],
  {
    files: ['**/*.{ts,tsx}'],
    extends: [tseslint.configs.strictTypeChecked, tseslint.configs.stylisticTypeChecked],
    // eslint-disable-next-line no-undef -- this file is CommonJS, run by Node: __dirname exists.
    languageOptions: { parserOptions: { projectService: true, tsconfigRootDir: __dirname } },
    rules: {
      ...typescriptRules,
      '@typescript-eslint/no-misused-promises': ['error', { checksVoidReturn: false }],
    },
  },
  prettierRecommended,
]);
