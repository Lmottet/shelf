// Shared by every TypeScript package and app in the repo (`pnpm format:check` holds them to it).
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

  overrides: [
    // YAML keeps the double quotes GitHub's and Docker's own examples use.
    { files: ['*.yml', '*.yaml'], options: { singleQuote: false } },
    // Tailwind classes in one order, on the web only: mobile styles with Uniwind and its own stylesheet.
    {
      files: ['apps/web/**'],
      options: {
        // Last, so that it works on what the import sorter leaves.
        plugins: ['@ianvs/prettier-plugin-sort-imports', 'prettier-plugin-tailwindcss'],
        tailwindStylesheet: './apps/web/src/index.css',
        tailwindFunctions: ['cn', 'cva'],
      },
    },
  ],
};
