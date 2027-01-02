import { describe, expect, it } from 'vitest';

import { positionWords } from './position';

describe('a Series position in words', () => {
  it('is the printed label, else the number as the language writes it', () => {
    expect(positionWords({ label: 'T4 – partie 1', position: 4.1 }, 'fr')).toBe('T4 – partie 1');
    expect(positionWords({ position: 4.1 }, 'fr')).toBe('4,1');
    expect(positionWords({ position: 4.1 }, 'en')).toBe('4.1');
    expect(positionWords({ position: null }, 'fr')).toBe('');
  });
});
