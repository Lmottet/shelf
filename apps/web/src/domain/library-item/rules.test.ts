import { describe, expect, it } from 'vitest';

import { anItem } from '@/test/library';

import { canBeLent, isAtHome, waysToHave } from './rules';

describe('what you can do with a book', () => {
  it.each([
    ['physical', ['owned', 'wishlist', 'borrowed']],
    ['ebook', ['owned', 'wishlist', 'borrowed']],
    ['audio', ['owned', 'wishlist']],
    [undefined, ['owned', 'wishlist', 'borrowed']],
  ] as const)('offers the ways to have a book of the Format %s', (format, ways) => {
    expect(waysToHave(format)).toEqual(ways);
  });

  it.each([
    ['yours at home', {}, true, true],
    ['yours and lent', { lent: true }, false, false],
    ['borrowed', { ownership: 'borrowed' }, false, false],
    ['on your Wishlist', { ownership: 'wishlist' }, false, false],
    ['your audiobook', { format: 'audio' }, true, false],
  ] as const)('tells whether a book, %s, is at home and can be lent', (_, options, atHome, lendable) => {
    const item = anItem('Kindred', options);

    expect([isAtHome(item), canBeLent(item)]).toEqual([atHome, lendable]);
  });
});
