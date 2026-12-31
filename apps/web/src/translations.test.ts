import { describe, expect, it } from 'vitest';

import { registered } from '@/libs/i18n/registry';

import './translations';

const sources = import.meta.glob<string>('./**/i18n/index.ts', { query: '?raw', import: 'default', eager: true });
const namespaces = Object.values(sources).flatMap((source) => /registerTranslations\('([^']+)'/.exec(source)?.[1] ?? []);

describe('every folder of strings', () => {
  it('is registered', () => {
    expect(namespaces.length).toBeGreaterThan(20);
    expect(Object.keys(registered.fr)).toEqual(expect.arrayContaining(namespaces));
  });
});
