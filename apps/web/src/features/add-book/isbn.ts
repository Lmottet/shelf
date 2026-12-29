import { normalizeIsbn } from '@shelf/shared';

/** What was typed, without the hyphens and spaces an ISBN is printed with. */
const bare = (typed: string) => typed.replaceAll(/[-\s]/g, '');

/** Ten characters that may be the start of an ISBN-13. */
const isUnfinished = (typed: string) => typed.length === 10 && /^97[89]/.test(typed);

/** The ISBN-13 to look up without being asked, once what is typed is complete and valid. */
export function completeIsbn(typed: string): string | null {
  return isUnfinished(bare(typed)) ? null : normalizeIsbn(typed);
}

/** Whether what is typed is long enough to be wrong rather than unfinished. */
export function isWrongIsbn(typed: string): boolean {
  const { length } = bare(typed);
  return normalizeIsbn(typed) === null && (length >= 13 || (length === 10 && !isUnfinished(bare(typed))));
}
