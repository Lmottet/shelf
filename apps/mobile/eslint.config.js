const { defineConfig, globalIgnores } = require('eslint/config');
const expoConfig = require('eslint-config-expo/flat');
const prettierRecommended = require('eslint-plugin-prettier/recommended');
const query = require('@tanstack/eslint-plugin-query');

// Prettier settings come from the repo root's .prettierrc.mjs, shared by every TypeScript package.
module.exports = defineConfig([
  globalIgnores(['dist/*', '.expo/*', 'android/*', 'ios/*', 'expo-env.d.ts', 'uniwind-types.d.ts']),
  expoConfig,
  ...query.configs['flat/recommended'],
  prettierRecommended,
]);
