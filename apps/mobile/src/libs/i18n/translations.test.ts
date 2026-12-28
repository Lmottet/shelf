import { describe, expect, it } from 'vitest';

// Registers every folder's strings.
import '@/features/crash/i18n';
import '@/features/display-name/i18n';
import '@/features/home/i18n';
import '@/features/sign-in/i18n';

import { registered } from './registry';

/** Every leaf path of a nested object, e.g. `home.apiReachable`. */
function keyPaths(node: unknown, prefix = ''): string[] {
  return typeof node !== 'object' || node === null
    ? [prefix]
    : Object.entries(node).flatMap(([key, child]) => keyPaths(child, prefix ? `${prefix}.${key}` : key));
}

describe("the app's strings", () => {
  it('have the same keys in French and English', () => {
    expect(keyPaths(registered.fr).sort()).toEqual(keyPaths(registered.en).sort());
  });

  it('have no empty message', () => {
    for (const language of ['en', 'fr'] as const) {
      for (const path of keyPaths(registered[language])) {
        const value = path.split('.').reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], registered[language]);
        expect(value, `${language}: ${path}`).toMatch(/\S/);
      }
    }
  });

  it('put a narrow no-break space (U+202F) before French double punctuation (DESIGN.md)', () => {
    for (const path of keyPaths(registered.fr)) {
      const value = path.split('.').reduce<unknown>((node, part) => (node as Record<string, unknown>)[part], registered.fr);
      expect(value, path).not.toMatch(/[ \u{A0}][:;!?»]|«[ \u{A0}]/u);
    }
  });
});
