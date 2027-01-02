import type { AudibleBook, ChosenBook, KnownBook } from '@/domain/library-item/audible-import';
import { planFor } from '@/domain/library-item/import-plan';

export interface Review {
  /** `done`: there is nothing to bring. */
  state: 'open' | 'done';
  note?: 'inLibrary' | 'willOwn' | 'willRead' | 'notBought';
  /** The suggested Edition is taken to be this recording. */
  isSame: boolean;
}

/** What the User said of the books looked up, by ASIN. */
export interface Choices {
  /** Ticked or unticked; untouched, a book bought is taken. */
  ticks: Readonly<Record<string, boolean>>;
  /** The suggested Edition is not this recording. */
  declined: readonly string[];
  /** To bring in with no dates. */
  undated: readonly string[];
}

export const NO_CHOICES: Choices = { ticks: {}, declined: [], undated: [] };

export interface Row {
  /** As it will be brought in. */
  book: AudibleBook;
  known: KnownBook;
  review: Review;
  isTaken: boolean;
  isUndated: boolean;
  /** Whether it has dates to take off or put back. */
  hasDates: boolean;
}

function rowOf(read: AudibleBook, known: KnownBook, { ticks, declined, undated }: Choices): Row {
  const isSame = known.suggestion !== undefined && !declined.includes(read.asin);
  const item = isSame || known.edition ? known.item : undefined;
  // A book already read keeps its dates: a listen with none could not be told from those recorded.
  const canDropDates = !item || item.reading_status === 'not_started';
  const isUndated = canDropDates && undated.includes(read.asin);
  const book = isUndated ? { ...read, passes: [{}] } : read;
  const plan = planFor(book.passes, item, known.recorded);

  let review: Review = { state: 'open', isSame, note: book.isBought ? undefined : 'notBought' };
  if (item && plan.ownership === 'own') review = { state: 'open', isSame, note: 'willOwn' };
  else if (item) review = plan.passes.length === 0 ? { state: 'done', isSame, note: 'inLibrary' } : { state: 'open', isSame, note: 'willRead' };

  return {
    book,
    known,
    review,
    isTaken: review.state === 'open' && (ticks[read.asin] ?? read.isBought),
    isUndated,
    hasDates: canDropDates && read.passes.some((pass) => pass.finished_on !== undefined),
  };
}

/** A row for each book looked up so far: `known` answers for the first of `books`, in their order. */
export const rowsOf = (books: readonly AudibleBook[], known: readonly KnownBook[], choices: Choices) =>
  known.flatMap((one, index) => {
    const read = books[index];
    return read ? [rowOf(read, one, choices)] : [];
  });

/** Those to bring in, each with the Edition accepted for it. */
export const chosenOf = (rows: readonly Row[]): ChosenBook[] =>
  rows.filter((row) => row.isTaken).map((row) => ({ book: row.book, editionId: row.review.isSame ? row.known.suggestion?.id : undefined }));
