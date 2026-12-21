import { describe, expect, it } from 'vitest';

import tokens from './tokens.css?raw';

// Uniwind (mobile) reads a theme only from `@layer theme`, with dark values on
// `:root:where(.dark)`; a bare `.dark { … }` is read as a utility class and dark mode is lost.
describe('tokens.css', () => {
  const css = tokens.replaceAll(/\/\*[\s\S]*?\*\//g, '');

  it('declares the tokens inside @layer theme', () => {
    expect(css).toMatch(/@layer theme\s*\{/);
  });

  it('puts light values on :root and dark values on :root:where(.dark)', () => {
    expect(css).toMatch(/:root\s*\{[^}]*--background:\s*oklch\(1 0 0\)/);
    expect(css).toMatch(/:root:where\(\.dark\)\s*\{[^}]*--background:\s*oklch\(0\.145 0 0\)/);
  });

  it('has no bare .dark rule, which Uniwind would take for a utility class', () => {
    expect(css).not.toMatch(/(^|[\s,}])\.dark\s*\{/);
  });

  it('stays plain CSS, with no Tailwind-only rules', () => {
    expect(css).not.toMatch(/@apply|@variant|@theme|@custom-variant/);
  });
});
