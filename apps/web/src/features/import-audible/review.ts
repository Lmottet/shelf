import type { AudibleBook, KnownBook } from '@/domain/library-item/audible-import';

export interface Review {
  /** `done`: there is nothing to bring. */
  state: 'open' | 'done';
  note?: 'inLibrary' | 'willOwn' | 'willRead' | 'notBought';
  /** The suggested Edition is taken to be this recording. */
  isSame: boolean;
}

/** What bringing a book in would do, the suggestion declined or not. */
export function reviewOf(book: AudibleBook, known: KnownBook, isDeclined: boolean): Review {
  const isSame = known.suggestion !== undefined && !isDeclined;
  const item = isSame || known.edition ? known.item : undefined;
  if (!item) return { state: 'open', isSame, note: book.isBought ? undefined : 'notBought' };
  if (item.ownership !== 'owned') return { state: 'open', isSame, note: 'willOwn' };
  // A book listened to twice may have had only one of the two brought in: it is looked at again.
  const hasNothingToRead = book.passes.length === 0 || (book.passes.length < 2 && item.reading_status !== 'not_started');
  return hasNothingToRead ? { state: 'done', isSame, note: 'inLibrary' } : { state: 'open', isSame, note: 'willRead' };
}
