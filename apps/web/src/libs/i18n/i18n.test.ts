import { describe, expect, it } from 'vitest';

import { resources as shared } from '@shelf/shared';

import { registered } from './registry';

// Registers every folder's strings.
import.meta.glob('../../**/i18n/index.ts', { eager: true });

/** Every string of a nested object, with its path. */
function messages(node: unknown, path = ''): [path: string, message: string][] {
  return typeof node === 'string'
    ? [[path, node]]
    : Object.entries(node as Record<string, unknown>).flatMap(([key, child]) => messages(child, path ? `${path}.${key}` : key));
}

/** The keys of a namespace, plural forms counted as one. */
const keys = (strings: object) => new Set(messages(strings).map(([path]) => path.replace(/_(one|other)$/, '')));

describe('French copy', () => {
  // DESIGN.md: a narrow no-break space (U+202F) before `: ; ! ?` and inside guillemets.
  it.each(messages({ ...shared.fr, ...registered.fr }))('has French spacing in %s', (_path, message) => {
    expect(message).not.toMatch(/[ \u{A0}][:;!?»]|«[ \u{A0}]/u);
  });
});

describe('the two languages', () => {
  it.each(Object.keys(registered.fr))('have the same keys in %s', (namespace) => {
    expect(keys(registered.en[namespace] ?? {})).toEqual(keys(registered.fr[namespace] ?? {}));
  });
});
