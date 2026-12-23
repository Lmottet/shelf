// Mirrors apps/api/src/isbn.rs (rule-examples.json holds both to the same examples), so the apps refuse what the API would refuse before calling it.

const isbn13Pattern = /^97[89]\d{10}$/;
const isbn10Pattern = /^\d{9}[\dXx]$/;

/** Weights 1, 3, 1, 3... over the 12 first digits. */
function isbn13CheckDigit(first12: string): number {
  const sum = Array.from(first12).reduce((total, digit, index) => total + Number(digit) * (index % 2 === 0 ? 1 : 3), 0);
  return (10 - (sum % 10)) % 10;
}

/** A 13-digit ISBN with a 978 or 979 prefix and a correct check digit. No separators. */
export function isValidIsbn13(isbn: string): boolean {
  return isbn13Pattern.test(isbn) && isbn13CheckDigit(isbn.slice(0, 12)) === Number(isbn[12]);
}

/** Converts a valid ISBN-10 (no separators, `X` or `x` as check digit) to its 978 ISBN-13; null if it is not valid. */
export function isbn10To13(isbn: string): string | null {
  if (!isbn10Pattern.test(isbn)) return null;
  const sum = Array.from(isbn).reduce((total, char, index) => total + (char === 'X' || char === 'x' ? 10 : Number(char)) * (10 - index), 0);
  if (sum % 11 !== 0) return null;
  const body = `978${isbn.slice(0, 9)}`;
  return `${body}${isbn13CheckDigit(body)}`;
}

/**
 * What the API does with an ISBN it is given: hyphens and spaces are dropped, a valid ISBN-10 is converted,
 * and only valid 978/979 ISBN-13s pass. Returns the ISBN-13, or null if the API would refuse the input.
 */
export function normalizeIsbn(input: string): string | null {
  const isbn = input.replaceAll(/[-\p{White_Space}]/gu, '');
  if (isbn.length === 10) return isbn10To13(isbn);
  return isValidIsbn13(isbn) ? isbn : null;
}
