import type { Ownership } from '@shelf/contract/model';

import type { Lookup } from '@/domain/edition/lookup-state';
import { useScannedLookups } from '@/domain/edition/queries';
import { useOwnItems } from '@/domain/library-item/queries';
import { waysToHave } from '@/domain/library-item/rules';
import { pressFor } from '@/domain/library-item/take';

import { useScanList } from './scan-list';
import { useAddScanned, type ReadyBook } from './use-add-scanned';

/** An audiobook is not borrowed: chosen so for the whole pile, it is yours. */
function possible(as: Ownership, lookup: Lookup | undefined): Ownership {
  let book;
  if (lookup?.state === 'found') book = lookup.edition;
  else if (lookup?.state === 'candidate') book = lookup.candidate;
  return book && !waysToHave(book.format).includes(as) ? 'owned' : as;
}

/** What the press will do with a book you have this way, or don't have. */
function outcomeOf(held: Ownership | undefined, chosen: Ownership) {
  const will = pressFor(held, chosen);
  if (will === 'add') return `add.${chosen}` as const;
  if (will === 'own') return held === 'borrowed' ? 'own.borrowed' : 'own.wishlist';
  if (will === 'borrow') return 'borrow';
  if (held === chosen) return `same.${chosen}` as const;
  return held === 'borrowed' ? 'stays.borrowed' : 'stays.owned';
}

/** One scanned book of the pile, and what can be done with it. */
export interface PileEntry {
  isbn: string;
  /** How it is chosen: its own choice, else the pile's. */
  as: Ownership;
  lookup: Lookup;
  /** What the press will do, once the book is found and your books are read. */
  outcome?: ReturnType<typeof outcomeOf>;
  /** Why the press could not add it. */
  failure: unknown;
  /** A press is under way. */
  isBusy: boolean;
  /** Whether a press can be made: your books are read. */
  canPress: boolean;
  choose: (as: Ownership) => void;
  /** Confirms a book only Google Books knows, and adds it. */
  confirm: () => void;
  /** Presses this book alone again, after a failure. */
  addAgain: () => void;
  remove: () => void;
}

/**
 * The books scanned and not yet added, each looked up as soon as it is here, and the presses that
 * add them. Rendered only while there are some: it reads your books.
 */
export function useScanPile() {
  const scans = useScanList();
  // Your books first: a long list's lookups must not take their place under the API's limit.
  const items = useOwnItems();
  const lookups = useScannedLookups(scans.books.map((book) => book.isbn));
  const { press, forget, isBusy, failures } = useAddScanned();
  const canPress = items.data !== undefined;

  const ready: ReadyBook[] = scans.books.flatMap(({ isbn, as }, index) => {
    const lookup = lookups[index];
    return lookup?.state === 'found' ? { isbn, edition: lookup.edition, as: possible(as, lookup) } : [];
  });

  const entries = scans.books.flatMap(({ isbn, as: chosen }, index) => {
    // One for each book, in their order.
    const lookup = lookups[index];
    if (!lookup) return [];
    const as = possible(chosen, lookup);
    const edition = lookup.state === 'found' ? lookup.edition : undefined;
    const entry: PileEntry = {
      isbn,
      as,
      lookup,
      outcome: edition && items.data ? outcomeOf(items.data.find((item) => item.edition.id === edition.id)?.ownership, as) : undefined,
      failure: failures.get(isbn),
      isBusy,
      canPress,
      choose: (next) => {
        scans.chooseFor(isbn, next);
      },
      confirm: () => {
        press([{ isbn, as }]);
      },
      addAgain: () => {
        press(ready.filter((book) => book.isbn === isbn));
      },
      remove: () => {
        forget(isbn);
        scans.remove(isbn);
      },
    };
    return [entry];
  });

  return {
    entries,
    /** The choice of every book that has none of its own. */
    choice: scans.choice,
    choose: scans.choose,
    canAddAll: !isBusy && ready.length > 0 && canPress,
    addAll: () => {
      // Oldest first, so that "just added" ends in the order of the list.
      press(ready.toReversed());
    },
    clear: () => {
      forget();
      scans.clear();
    },
    isBusy,
    /** Set when your books could not be read, which every press waits for. */
    itemsFailure: items.isLoadingError ? { error: items.error, retry: () => void items.refetch() } : undefined,
  };
}
