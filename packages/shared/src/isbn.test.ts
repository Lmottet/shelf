import { describe, expect, it } from 'vitest';

import { isbn10To13, isValidIsbn13, normalizeIsbn } from './index';
import examples from './rule-examples.json';

// Worked examples with published check digits, so no expected value is computed here.
describe('isValidIsbn13', () => {
  it.each(['9780306406157', '9791090636071'])('accepts a 978 or 979 ISBN-13 with a correct check digit (%s)', (isbn) => {
    expect(isValidIsbn13(isbn)).toBe(true);
  });

  it('refuses a wrong check digit', () => {
    expect(isValidIsbn13('9780306406158')).toBe(false);
  });

  it('refuses a correct checksum outside the 978/979 prefixes, like an ISSN barcode', () => {
    expect(isValidIsbn13('9771234567003')).toBe(false);
  });

  it.each(['978030640615', '97803064061577', '978-0306406157', '978030640615X'])('refuses anything but 13 digits (%s)', (isbn) => {
    expect(isValidIsbn13(isbn)).toBe(false);
  });
});

describe('isbn10To13', () => {
  it('converts a valid ISBN-10 to its 978 ISBN-13', () => {
    expect(isbn10To13('0306406152')).toBe('9780306406157');
  });

  it('accepts X as the check digit, in either case', () => {
    expect(isbn10To13('080442957X')).toBe('9780804429573');
    expect(isbn10To13('080442957x')).toBe('9780804429573');
  });

  it('refuses a wrong ISBN-10 check digit', () => {
    expect(isbn10To13('0306406153')).toBeNull();
  });

  it.each(['030640615', '03064061522', 'X306406152', '03064O6152'])('refuses anything that is not an ISBN-10 (%s)', (isbn) => {
    expect(isbn10To13(isbn)).toBeNull();
  });
});

describe('normalizeIsbn', () => {
  it.each(examples.isbn.accepted)('normalises $input as the API does', ({ input, value }) => {
    expect(normalizeIsbn(input)).toBe(value);
  });

  it.each(examples.isbn.refused)('refuses %j, as the API does', (input) => {
    expect(normalizeIsbn(input)).toBeNull();
  });
});
