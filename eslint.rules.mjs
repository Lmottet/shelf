// Rule settings shared by every TypeScript package's ESLint config. Plain objects only, with no
// plugin imports: each package installs its own plugins (pnpm doesn't hoist them to the root), so
// the root can't load them. A package spreads the groups whose plugins it has.

/** typescript-eslint, on top of `strictTypeChecked` + `stylisticTypeChecked`. */
export const typescriptRules = {
  '@typescript-eslint/no-explicit-any': 'error',
  '@typescript-eslint/no-floating-promises': ['error', { ignoreVoid: true }],
  '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
  '@typescript-eslint/switch-exhaustiveness-check': 'error',
  // Rest siblings: dropping a key by destructuring.
  '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', ignoreRestSiblings: true }],
  'no-restricted-syntax': ['error', { selector: 'TSEnumDeclaration', message: 'Prefer union types or `as const`.' }],
};

/** eslint-plugin-unicorn and eslint-plugin-sonarjs, on top of their `recommended` configs. */
export const styleRules = {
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
};
