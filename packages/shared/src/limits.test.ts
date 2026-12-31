import { describe, expect, it } from 'vitest';

import { isWithin, LIMITS } from './limits';
import examples from './rule-examples.json';

describe('the limits copied from the API', () => {
  it('are those of the examples', () => {
    expect(LIMITS).toEqual(examples.limits);
  });

  it('count characters as the API does, not UTF-16 units', () => {
    expect(isWithin('📚📚', 2)).toBe(true);
    expect(isWithin('📚📚📚', 2)).toBe(false);
  });
});
