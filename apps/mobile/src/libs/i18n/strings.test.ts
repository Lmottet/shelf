import { describe, expect, it } from 'vitest';

import { appStrings } from './strings';

/** Every leaf path of a nested object, e.g. `home.apiReachable`. */
function keyPaths(node: unknown, prefix = ''): string[] {
  return typeof node !== 'object' || node === null
    ? [prefix]
    : Object.entries(node).flatMap(([key, child]) => keyPaths(child, prefix ? `${prefix}.${key}` : key));
}

describe("the app's strings", () => {
  it('have the same keys in French and English', () => {
    expect(keyPaths(appStrings.fr).sort()).toEqual(keyPaths(appStrings.en).sort());
  });

  it('have no empty message', () => {
    for (const language of ['en', 'fr'] as const) {
      for (const path of keyPaths(appStrings[language])) {
        const value = path.split('.').reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], appStrings[language]);
        expect(value, `${language}: ${path}`).toMatch(/\S/);
      }
    }
  });

  it('put a narrow no-break space (U+202F) before French double punctuation (DESIGN.md)', () => {
    for (const path of keyPaths(appStrings.fr)) {
      const value = path.split('.').reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], appStrings.fr);
      expect(value, path).not.toMatch(/[ \u{A0}][:;!?»]|«[ \u{A0}]/u);
    }
  });
});
