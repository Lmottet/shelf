import { useRef, useState } from 'react';

import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { useConfirmLookup } from '@/domain/edition/queries';
import { useReadOwnItems } from '@/domain/library-item/queries';
import { pressFor, useChange, useTake, type Taken } from '@/domain/library-item/take';
import { useAskLender } from '@/features/library-item/LenderAsk';

import { useAdded } from './Added';
import { useScanList } from './scan-list';
import { addedBook } from './use-add-book';

/** A scanned book to be added, as chosen. */
export interface ReadyBook {
  isbn: string;
  /** None for a book only Google Books knows: pressing it confirms it first. */
  edition?: Edition;
  as: Ownership;
}

/**
 * The scan list's press: adds its books as chosen, one after another. Each leaves the list as it is
 * done; one that fails stays, with what went wrong.
 */
export function useAddScanned() {
  const askLender = useAskLender();
  const take = useTake(askLender);
  const change = useChange(askLender);
  const confirm = useConfirmLookup();
  const readOwnItems = useReadOwnItems();
  const scans = useScanList();
  const { add } = useAdded();
  const isBusyRef = useRef(false);
  const [isBusy, setIsBusy] = useState(false);
  const [failures, setFailures] = useState<ReadonlyMap<string, unknown>>(() => new Map());

  const fail = (isbn: string, error: unknown) => {
    setFailures((held) => new Map(held).set(isbn, error));
  };

  /** The book as added or changed, `null` if who lent it was not said, nothing for one there is nothing to do with. */
  const put = async (edition: Edition, as: Ownership, items: readonly OwnLibraryItem[]): Promise<Taken | null | undefined> => {
    const held = items.find((item) => item.edition.id === edition.id);
    if (!held) return take(edition, as);
    return pressFor(held.ownership, as) === 'skip' ? undefined : change(held, as);
  };

  const run = async (books: readonly ReadyBook[]) => {
    setFailures((held) => new Map([...held].filter(([isbn]) => books.every((book) => book.isbn !== isbn))));
    let items: readonly OwnLibraryItem[];
    try {
      items = await readOwnItems();
    } catch (error) {
      for (const { isbn } of books) fail(isbn, error);
      return;
    }
    for (const book of books) {
      try {
        const edition = book.edition ?? (await confirm.mutateAsync(book.isbn));
        const done = await put(edition, book.as, items);
        // Kept in the list, to be pressed again.
        if (done === null) continue;
        if (done) add(addedBook(done.item, done.loan));
        scans.remove(book.isbn);
      } catch (error) {
        fail(book.isbn, error);
      }
    }
  };

  return {
    press: (books: readonly ReadyBook[]) => {
      if (isBusyRef.current) return;
      isBusyRef.current = true;
      setIsBusy(true);
      void run(books).finally(() => {
        isBusyRef.current = false;
        setIsBusy(false);
      });
    },
    /** Drops what went wrong with a book leaving the list, or with all of them. */
    forget: (isbn?: string) => {
      setFailures((held) => new Map(isbn === undefined ? [] : [...held].filter(([other]) => other !== isbn)));
    },
    isBusy,
    failures,
  };
}
