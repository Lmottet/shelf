import type { AudibleBook, KnownBook } from '@/domain/library-item/audible-import';

export interface Review {
  /** `done`: there is nothing to bring. */
  state: 'open' | 'done';
  note?: 'inLibrary' | 'willOwn' | 'willRead' | 'notBought';
  /** The suggested Edition is taken to be this recording. */
  isSame: boolean;
  /** A book already read keeps its dates: a listen with none could not be told from those recorded. */
  canDropDates: boolean;
}

/** What bringing a book in would do, the suggestion declined or not. */
export function reviewOf(book: AudibleBook, known: KnownBook, isDeclined: boolean): Review {
  const isSame = known.suggestion !== undefined && !isDeclined;
  const item = isSame || known.edition ? known.item : undefined;
  const same = { isSame, canDropDates: !item || item.reading_status === 'not_started' };
  if (!item) return { state: 'open', ...same, note: book.isBought ? undefined : 'notBought' };
  if (item.ownership !== 'owned') return { state: 'open', ...same, note: 'willOwn' };
  return known.toRead.length === 0 ? { state: 'done', ...same, note: 'inLibrary' } : { state: 'open', ...same, note: 'willRead' };
}
