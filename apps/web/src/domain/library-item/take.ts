import { useMutation } from '@tanstack/react-query';

import type { Edition, NewLoan, Ownership, OwnLibraryItem } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { partyName } from '@/domain/loan/party';
import { useAddBorrowedItem, useReadBorrowed, useReadOpenLoan, useStartLoanOn } from '@/domain/loan/queries';

import { useAddItem, useOwnAsBorrowed, useOwnAsOwned, useReadOwnItems } from './queries';

/** A Loan of the book to you, already recorded. */
export interface RecordedLoan {
  /** `null` if they have no name. */
  lenderName: string | null;
}

/** Whether "from whom?" is still to ask of a book: borrowed, with no Loan recorded. */
export const isLenderUnknown = (how: Ownership, loan?: RecordedLoan) => how === 'borrowed' && loan === undefined;

/** An item as put in your Library. */
export interface Taken {
  item: OwnLibraryItem;
  /** None when nothing says who lent it. */
  loan?: RecordedLoan;
}

/** Who is lending you a book, as answered before it is put in your Library. */
export interface Lender {
  loan: NewLoan;
  name: string;
}

/**
 * Asks who lent a book, and has `save` write the answer while the question is still on screen: a
 * refused write is said there, and can be sent again. Answers once `save` is through, or `null` when
 * the question is closed.
 */
export type AskLender = (book: { editionId: string; title: string }, save: (lender: Lender) => Promise<void>) => Promise<Lender | null>;

/** Records the Loan of an item in your Library, already borrowed. */
function useRecordLoan() {
  const start = useStartLoanOn();
  return async (item: OwnLibraryItem, lender: Lender) => {
    await start.mutateAsync({ itemId: item.id, loan: lender.loan });
  };
}

/**
 * Borrows a book once it is said from whom: `write` makes it borrowed, then its Loan is recorded.
 * Sent again after a refused Loan, only the Loan is: the book is written once.
 */
function useBorrow(askLender: AskLender) {
  const recordLoan = useRecordLoan();
  return async (book: { editionId: string; title: string }, write: () => Promise<OwnLibraryItem>, ask = askLender): Promise<Taken | null> => {
    const written: { item?: OwnLibraryItem; conflict?: ApiError } = {};
    const lender = await ask(book, async (answer) => {
      try {
        written.item ??= await write();
      } catch (error) {
        // Not a refusal to say in the question: the book is there already, which the caller sorts out.
        if (!(error instanceof ApiError && error.code === 'conflict')) throw error;
        written.conflict = error;
        return;
      }
      await recordLoan(written.item, answer);
    });
    if (written.conflict) throw written.conflict;
    // Closed after the book was written: its page asks again.
    if (!written.item) return null;
    return lender ? { item: written.item, loan: { lenderName: lender.name } } : { item: written.item };
  };
}

/** Takes the Loan a member recorded having lent you this book, if there is one still to take. */
function useTakeLoan() {
  const readBorrowed = useReadBorrowed();
  const borrowedAdder = useAddBorrowedItem();

  return async (editionId: string): Promise<Taken | undefined> => {
    const loans = await readBorrowed();
    const found = loans.find((other) => other.edition.id === editionId && !other.returned_on && !other.library_item_id);
    return found && { item: await borrowedAdder.mutateAsync(found.id), loan: { lenderName: partyName(found.other) || null } };
  };
}

/** What a press does with a book, by how you have it already and how it is chosen. It never takes anything away. */
export function pressFor(held: Ownership | undefined, chosen: Ownership): 'add' | 'own' | 'borrow' | 'skip' {
  if (held === undefined) return 'add';
  if (held === 'owned' || held === chosen) return 'skip';
  if (chosen === 'owned') return 'own';
  return held === 'wishlist' && chosen === 'borrowed' ? 'borrow' : 'skip';
}

/**
 * "I borrowed it" for a Wishlist entry: the Loan a member recorded if there is one, else who lent it
 * is asked first. `null` when that is closed: the entry stays on the Wishlist.
 */
export function useBorrowWished(askLender: AskLender) {
  const takeLoan = useTakeLoan();
  const borrow = useOwnAsBorrowed();
  const borrowFrom = useBorrow(askLender);

  return async (item: OwnLibraryItem, ask = askLender): Promise<Taken | null> =>
    (await takeLoan(item.edition.id)) ??
    (await borrowFrom({ editionId: item.edition.id, title: item.edition.title }, () => borrow.mutateAsync(item.id), ask));
}

/** An owned item said to be borrowed, once it is said from whom. */
export function useMarkBorrowed(askLender: AskLender) {
  const set = useOwnAsBorrowed();
  const borrowFrom = useBorrow(askLender);
  return useMutation({
    meta: { modifies: [] },
    mutationFn: (item: OwnLibraryItem) => borrowFrom({ editionId: item.edition.id, title: item.edition.title }, () => set.mutateAsync(item.id)),
  });
}

/**
 * Changes an item you already have into the chosen one; one there is nothing to do with is answered
 * as it is, and `null` means the question of who lent it was closed.
 */
export function useChange(askLender: AskLender) {
  const own = useOwnAsOwned();
  const borrowWished = useBorrowWished(askLender);

  return async (item: OwnLibraryItem, chosen: Ownership, ask = askLender): Promise<Taken | null> => {
    const will = pressFor(item.ownership, chosen);
    if (will === 'own') return { item: await own.mutateAsync(item.id) };
    return will === 'borrow' ? borrowWished(item, ask) : { item };
  };
}

/** Puts one book in your Library as chosen, whether or not it turns out to be there already. */
export function useTake(askLender: AskLender) {
  const takeLoan = useTakeLoan();
  const itemAdder = useAddItem();
  const borrowFrom = useBorrow(askLender);
  const recordLoan = useRecordLoan();
  const change = useChange(askLender);
  const readOwnItems = useReadOwnItems();
  const readOpenLoan = useReadOpenLoan();

  const add = async (edition: Edition, how: Ownership, ask: AskLender): Promise<Taken | null> => {
    const put = () => itemAdder.mutateAsync({ edition_id: edition.id, ownership: how });
    // A member who recorded lending it to you is linked to, and nothing is asked.
    return how === 'borrowed'
      ? ((await takeLoan(edition.id)) ?? (await borrowFrom({ editionId: edition.id, title: edition.title }, put, ask)))
      : { item: await put() };
  };

  return async (edition: Edition, how: Ownership): Promise<Taken | null> => {
    // A press asks once, also when a refused add turns into a change.
    const answered: { lender?: Lender } = {};
    const ask: AskLender = async (book, save) => {
      const known = answered.lender;
      if (known) {
        await save(known);
        return known;
      }
      return askLender(book, async (lender) => {
        await save(lender);
        answered.lender = lender;
      });
    };
    try {
      return await add(edition, how, ask);
    } catch (error) {
      if (!(error instanceof ApiError && error.code === 'conflict')) throw error;
      // It got there first, by a replayed press or from elsewhere. A Wishlist entry refuses an add too.
      const items = await readOwnItems();
      const now = items.find((item) => item.edition.id === edition.id);
      if (!now) throw error;
      const taken = await change(now, how, ask);
      if (!taken || now.ownership !== 'borrowed' || taken.item.ownership !== 'borrowed' || taken.loan) return taken;
      // Borrowed already, and still: from whom may be recorded. If not, what was just answered is.
      const open = await readOpenLoan(now.id);
      if (open) return { ...taken, loan: open };
      if (!answered.lender) return taken;
      await recordLoan(taken.item, answered.lender);
      return { ...taken, loan: { lenderName: answered.lender.name } };
    }
  };
}

/** A press that puts an Edition in your Library. */
export function useTakeEdition(askLender: AskLender, onTaken: (taken: Taken) => void) {
  const take = useTake(askLender);
  return useMutation({
    // What it calls declares what it changes.
    meta: { modifies: [] },
    mutationFn: ({ edition, how }: { edition: Edition; how: Ownership }) => take(edition, how),
    onSuccess: (taken) => {
      if (taken) onTaken(taken);
    },
  });
}

/** "I borrowed it", pressed on a Wishlist entry. */
export function useBorrowPress(item: OwnLibraryItem, askLender: AskLender, onBorrowed: (taken: Taken) => void) {
  const borrow = useBorrowWished(askLender);
  return useMutation({
    meta: { modifies: [] },
    mutationFn: () => borrow(item),
    onSuccess: (taken) => {
      if (taken) onBorrowed(taken);
    },
  });
}
