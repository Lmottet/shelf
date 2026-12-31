import { describe, expect, it } from 'vitest';

import { minutesBetween } from './length';

const from = '2026-03-01T10:00:00Z';

describe('minutesBetween', () => {
  it('counts whole minutes, less the Pauses', () => {
    expect(minutesBetween(from, '2026-03-01T10:36:59Z')).toBe(36);
    expect(minutesBetween(from, Date.parse('2026-03-01T11:00:00Z'), 300)).toBe(55);
  });

  it('is never less than nothing', () => {
    expect(minutesBetween(from, '2026-03-01T09:59:00Z')).toBe(0);
  });
});
