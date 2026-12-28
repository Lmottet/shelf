import { describe, expect, it } from 'vitest';

import { resources } from './i18n';

/** Every string of a nested object, with its path. */
function messages(node: unknown, path = ''): [path: string, message: string][] {
  return typeof node === 'string'
    ? [[path, node]]
    : Object.entries(node as Record<string, unknown>).flatMap(([key, child]) => messages(child, path ? `${path}.${key}` : key));
}

describe('French copy', () => {
  // DESIGN.md: a narrow no-break space (U+202F) before `: ; ! ?` and inside guillemets.
  it.each(messages(resources.fr))('has French spacing in %s', (_path, message) => {
    expect(message).not.toMatch(/[ \u{A0}][:;!?»]|«[ \u{A0}]/u);
  });
});
