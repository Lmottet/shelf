import { describe, expect, it } from 'vitest';

import { LIMITS } from '@shelf/shared';

import { coverProblem, isBlankOrWithin, isTypedIsbn, isTypedYear, titleProblem } from './field-rules';

describe('what a typed Edition field may hold', () => {
  it('a title that is there and not too long', () => {
    expect(titleProblem('  ')).toBe('required');
    expect(titleProblem('a'.repeat(LIMITS.title + 1))).toBe('tooLong');
    expect(titleProblem(' Kindred ')).toBeNull();
  });

  it('a whole number in range, or nothing', () => {
    expect(['', '1', '59'].every((typed) => isBlankOrWithin(typed, 1, 59))).toBe(true);
    expect(['0', '60', '1.5', '-1', 'x'].some((typed) => isBlankOrWithin(typed, 1, 59))).toBe(false);
    expect(isTypedYear('1979')).toBe(true);
    expect(isTypedYear('0')).toBe(false);
  });

  it('an ISBN or nothing', () => {
    expect(isTypedIsbn('')).toBe(true);
    expect(isTypedIsbn('978-0-8070-8369-7')).toBe(true);
    expect(isTypedIsbn('123')).toBe(false);
  });

  it('an https address of a size the API takes, or nothing', () => {
    expect(coverProblem(' ')).toBeNull();
    expect(coverProblem('ftp://example.com/a.jpg')).toBe('address');
    expect(coverProblem(`https://example.com/${'é'.repeat(LIMITS.coverUrlBytes / 2)}`)).toBe('tooLong');
    expect(coverProblem('https://example.com/a.jpg')).toBeNull();
  });
});
