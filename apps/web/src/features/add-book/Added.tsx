import { createContext, use, useMemo, useRef, useState, type ReactNode, type RefObject } from 'react';

import type { Ownership } from '@shelf/contract/model';

import { isLenderUnknown, type RecordedLoan } from '@/features/library-item/use-take-book';

/** A book added since the page was opened. */
export interface AddedBook {
  itemId: string;
  editionId: string;
  title: string;
  author: string;
  cover?: string | null;
  how: Ownership;
  /** A borrowed book's Loan, once recorded. */
  loan?: RecordedLoan;
}

interface Added {
  /** Newest first. */
  books: readonly AddedBook[];
  /** The borrowed book whose "who lent it" form is open. */
  asking: string | null;
  /** Whether that form holds something typed and not saved. */
  dirtyRef: RefObject<boolean>;
  add: (book: AddedBook) => void;
  ask: (itemId: string | null) => void;
  lent: (itemId: string, lender: string) => void;
}

const AddedContext = createContext<Added | null>(null);

/** Holds what was added while you are on the pages that add, the by-hand one included. */
export function AddedProvider({ children }: Readonly<{ children: ReactNode }>) {
  const [books, setBooks] = useState<readonly AddedBook[]>([]);
  const [asking, setAsking] = useState<string | null>(null);
  const dirtyRef = useRef(false);
  const value = useMemo<Added>(
    () => ({
      books,
      asking,
      dirtyRef,
      add: (book) => {
        setBooks((held) => [book, ...held.filter((other) => other.itemId !== book.itemId)]);
        // A form being filled in keeps its place.
        if (isLenderUnknown(book.how, book.loan) && !dirtyRef.current) setAsking(book.itemId);
      },
      ask: setAsking,
      lent: (itemId, lender) => {
        setBooks((held) => held.map((book) => (book.itemId === itemId ? { ...book, loan: { lenderName: lender } } : book)));
        setAsking((current) => (current === itemId ? null : current));
      },
    }),
    [books, asking],
  );
  return <AddedContext value={value}>{children}</AddedContext>;
}

export function useAdded(): Added {
  const added = use(AddedContext);
  if (!added) throw new Error('useAdded needs an AddedProvider');
  return added;
}
