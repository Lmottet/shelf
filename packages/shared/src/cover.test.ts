import { describe, expect, it } from 'vitest';

import { COVER_TONES, coverTitleStep, coverTone } from './index';

describe('coverTone', () => {
  it('gives the same tone to the same seed, so a placeholder cover never changes colour', () => {
    expect(coverTone('9780306406157')).toBe(coverTone('9780306406157'));
  });

  it('always answers one of the tones tokens.css defines', () => {
    for (const seed of ['', 'a', 'Le Petit Prince', '9791090636071', 'Œuvres complètes — tome 1']) {
      expect(COVER_TONES).toContain(coverTone(seed));
    }
  });

  it('spreads a shelf of different books over every tone', () => {
    const seen = new Set(Array.from({ length: 60 }, (_, i) => coverTone(`978000000${String(i).padStart(4, '0')}`)));
    expect(seen.size).toBe(COVER_TONES.length);
  });
});

describe('coverTitleStep', () => {
  it('keeps the full title size when every word fits the cover', () => {
    expect(coverTitleStep('Le Petit Prince', 'md')).toBe(0);
    expect(coverTitleStep('Beloved', 'sm')).toBe(0);
  });

  it.each([
    ['Americanah', 'md', 1],
    ['Middlemarch', 'md', 1],
    ['Frankenstein', 'md', 2],
    ['Middlemarch', 'sm', 2],
    ['Americanah', 'sm', 2],
    ['Frankenstein', 'lg', 1],
  ] as const)('steps %s down on a %s cover, so a word never breaks in the middle', (title, size, step) => {
    expect(coverTitleStep(title, size)).toBe(step);
  });

  it('measures the longest word, not the whole title', () => {
    expect(coverTitleStep('À la recherche du temps perdu', 'md')).toBe(0);
  });
});
