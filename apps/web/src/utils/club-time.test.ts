import { describe, expect, it } from 'vitest';

import { fromClubTime, toClubTime } from './club-time';

describe('a year still being typed', () => {
  it('converts without throwing', () => {
    expect(() => fromClubTime('0002-01-14T19:00')).not.toThrow();
  });
});

describe('the club’s time', () => {
  it.each([
    ['2026-01-14T19:00', '2026-01-14T18:00:00.000Z'],
    ['2026-07-14T19:00', '2026-07-14T17:00:00.000Z'],
    // Either side of the spring and autumn changes.
    ['2026-03-29T01:30', '2026-03-29T00:30:00.000Z'],
    ['2026-03-29T03:30', '2026-03-29T01:30:00.000Z'],
    ['2026-10-25T01:30', '2026-10-24T23:30:00.000Z'],
    ['2026-10-25T03:30', '2026-10-25T02:30:00.000Z'],
  ])('reads %s in Paris as %s, and back', (typed, instant) => {
    expect(fromClubTime(typed)).toBe(instant);
    expect(toClubTime(instant)).toBe(typed);
  });
});
