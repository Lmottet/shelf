import { describe, expect, it } from 'vitest';

import { completeIsbn, isWrongIsbn } from './isbn';

describe('completeIsbn', () => {
  it.each([
    ['9780441478125', '9780441478125'],
    ['978-0-441-47812-5', '9780441478125'],
    ['0306406152', '9780306406157'],
    ['044147812', null],
    ['9780441478126', null],
  ])('reads %s', (typed, isbn) => {
    expect(completeIsbn(typed)).toBe(isbn);
  });

  it('waits for the rest of ten characters that may start an ISBN-13', () => {
    // A valid ISBN-10 that starts with 978.
    expect(completeIsbn('9781234560')).toBeNull();
    expect(isWrongIsbn('9781234560')).toBe(false);
  });

  it('calls wrong only what is long enough', () => {
    expect(isWrongIsbn('97804414')).toBe(false);
    expect(isWrongIsbn('9780441478126')).toBe(true);
    expect(isWrongIsbn('1234567890')).toBe(true);
  });
});
