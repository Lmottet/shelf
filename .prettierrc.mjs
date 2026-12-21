// Shared by every TypeScript package and app in the repo (ESLint runs it through eslint-plugin-prettier).
/** @type {import("@ianvs/prettier-plugin-sort-imports").PrettierConfig} */
export default {
  printWidth: 150,
  singleQuote: true,
  jsxSingleQuote: true,
  semi: true,
  tabWidth: 2,
  trailingComma: 'all',
  endOfLine: 'lf',
  bracketSameLine: false,
  arrowParens: 'always',

  plugins: ['@ianvs/prettier-plugin-sort-imports'],
  importOrder: [
    '^react$',
    '^react-dom$',
    '^react-dom/(.*)$',
    '',
    '^@tanstack/(.*)$',
    '',
    '<BUILTIN_MODULES>',
    '',
    '<THIRD_PARTY_MODULES>',
    '',
    '^@shelf/(.*)$',
    '',
    '^@/(.*)$',
    '^~/(.*)$',
    '',
    '^[.]',
    '',
    String.raw`\.css$`,
  ],

  // YAML keeps the double quotes GitHub's and Docker's own examples use.
  overrides: [{ files: ['*.yml', '*.yaml'], options: { singleQuote: false } }],
};
