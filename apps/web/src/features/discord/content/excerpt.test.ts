import { describe, expect, it } from 'vitest';

import { excerpt } from './excerpt';

describe('the excerpt naming a text', () => {
  it('is the text itself when it is one short line', () => {
    expect(excerpt('  Milk first  ')).toBe('Milk first');
  });

  it('is cut after the first line, or after 40 characters counted as code points', () => {
    expect(excerpt('Milk\nthen tea')).toBe('Milk…');
    expect(excerpt('🎵'.repeat(41))).toBe(`${'🎵'.repeat(40)}…`);
  });
});
