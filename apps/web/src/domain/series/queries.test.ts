import { describe, expect, it } from 'vitest';

import { isSameSeries } from './queries';

describe('isSameSeries', () => {
  it.each([
    ['L’Étranger', "l'etranger", true],
    ['The  Witcher ', 'the witcher', true],
    ['L’Assassin royal', 'LAssassin royal', false],
    ['Dune', 'Dune Saga', false],
  ])('says whether “%s” and “%s” are one Series', (a, b, isSame) => {
    expect(isSameSeries(a, b)).toBe(isSame);
  });
});
