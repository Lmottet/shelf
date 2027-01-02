import type { Edition } from '@shelf/contract/model';
import { isWithin, LIMITS, normalizeIsbn } from '@shelf/shared';

// What a typed field of an Edition may hold, as the API takes it. The forms say why in their own words.

export function titleProblem(typed: string): 'required' | 'tooLong' | null {
  const title = typed.trim();
  if (title === '') return 'required';
  return isWithin(title, LIMITS.title) ? null : 'tooLong';
}

/** A whole number in range, or nothing typed. */
export function isBlankOrWithin(typed: string, min: number, max: number): boolean {
  return typed === '' || (/^\d+$/.test(typed) && Number(typed) >= min && Number(typed) <= max);
}

export const isTypedYear = (typed: string) => isBlankOrWithin(typed, 1, 9999);

export const isTypedIsbn = (typed: string) => typed.trim() === '' || normalizeIsbn(typed) !== null;

export function coverProblem(typed: string): 'address' | 'tooLong' | null {
  const address = typed.trim();
  if (address === '') return null;
  if (!/^https:\/\/\S+$/.test(address)) return 'address';
  return new TextEncoder().encode(address).length <= LIMITS.coverUrlBytes ? null : 'tooLong';
}

export const hasTooManyAuthors = (count: number) => count > LIMITS.editionAuthors;

/** Typed in or imported from Audible: no provider supplied it, so its ISBN can be changed. */
export const isManual = (edition: Pick<Edition, 'source'>) => edition.source === 'manual' || edition.source === 'audible';
