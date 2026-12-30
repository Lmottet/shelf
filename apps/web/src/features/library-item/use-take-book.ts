import { useMutation, useQueryClient } from '@tanstack/react-query';

import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { useAddItem, useOwnAsBorrowed, useOwnAsOwned, useReadOwnItems } from '@/domain/library-item/queries';
import { borrowedQuery, useAddBorrowedItem, useReadOpenLoan } from '@/domain/loan/queries';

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

/** Takes the Loan a member recorded having lent you this book, if there is one still to take. */
function useTakeLoan() {
  const queryClient = useQueryClient();
  const borrowedAdder = useAddBorrowedItem();

  return async (editionId: string): Promise<Taken | undefined> => {
    const loans = await queryClient.query({ ...borrowedQuery, staleTime: 0 });
    const found = loans.find((other) => other.edition.id === editionId && !other.returned_on && !other.borrowed_item_id);
    return found && { item: await borrowedAdder.mutateAsync(found.id), loan: { lenderName: found.lender.display_name ?? null } };
  };
}

/** What a press does with a book, by how you have it already and how it is chosen. It never takes anything away. */
export function pressFor(held: Ownership | undefined, chosen: Ownership): 'add' | 'own' | 'borrow' | 'skip' {
  if (held === undefined) return 'add';
  if (held === 'owned' || held === chosen) return 'skip';
  if (chosen === 'owned') return 'own';
  return held === 'wishlist' && chosen === 'borrowed' ? 'borrow' : 'skip';
}

/** "I borrowed it" for a Wishlist entry: the Loan a member recorded if there is one. Without one, ask from whom. */
export function useBorrowWished() {
  const takeLoan = useTakeLoan();
  const borrow = useOwnAsBorrowed();

  return async (item: OwnLibraryItem): Promise<Taken> => (await takeLoan(item.edition.id)) ?? { item: await borrow.mutateAsync(item.id) };
}

/** Changes an item you already have into the chosen one; one there is nothing to do with is answered as it is. */
export function useChange() {
  const own = useOwnAsOwned();
  const borrowWished = useBorrowWished();

  return async (item: OwnLibraryItem, chosen: Ownership): Promise<Taken> => {
    const will = pressFor(item.ownership, chosen);
    if (will === 'own') return { item: await own.mutateAsync(item.id) };
    return will === 'borrow' ? borrowWished(item) : { item };
  };
}

/** Puts one book in your Library as chosen, whether or not it turns out to be there already. */
export function useTake() {
  const takeLoan = useTakeLoan();
  const itemAdder = useAddItem();
  const change = useChange();
  const readOwnItems = useReadOwnItems();
  const readOpenLoan = useReadOpenLoan();

  const add = async (edition: Edition, how: Ownership): Promise<Taken> => {
    // A member who recorded lending it to you is linked to, and nothing is asked.
    const lent = how === 'borrowed' ? await takeLoan(edition.id) : undefined;
    return lent ?? { item: await itemAdder.mutateAsync({ edition_id: edition.id, ownership: how }) };
  };

  return async (edition: Edition, how: Ownership): Promise<Taken> => {
    try {
      return await add(edition, how);
    } catch (error) {
      if (!(error instanceof ApiError && error.code === 'conflict')) throw error;
      // It got there first, by a replayed press or from elsewhere. A Wishlist entry refuses an add too.
      const items = await readOwnItems();
      const now = items.find((item) => item.edition.id === edition.id);
      if (!now) throw error;
      const taken = await change(now, how);
      // Borrowed already, and still: from whom may be recorded, and is then not asked again.
      return now.ownership === 'borrowed' && taken.item.ownership === 'borrowed' && !taken.loan
        ? { ...taken, loan: await readOpenLoan(now.id) }
        : taken;
    }
  };
}

/** The presses that put a book in your Library. `onTaken` runs once it is there, with the Loan if one was recorded. */
export function useTakeBook(onTaken: (item: OwnLibraryItem, loan?: RecordedLoan) => void) {
  const take = useTake();
  const own = useOwnAsOwned();

  const put = useMutation({
    // What it calls declares what it changes.
    meta: { modifies: [] },
    mutationFn: ({ edition, how }: { edition: Edition; how: Ownership }) => take(edition, how),
    onSuccess: ({ item, loan }) => {
      onTaken(item, loan);
    },
  });

  return {
    add: (edition: Edition, how: Ownership) => {
      own.reset();
      put.mutate({ edition, how });
    },
    /** "Got it" on the Wishlist, "I own it now" on a borrowed book. */
    ownIt: (itemId: string) => {
      put.reset();
      own.mutate(itemId, {
        onSuccess: (item) => {
          onTaken(item);
        },
      });
    },
    isBusy: put.isPending || own.isPending,
    error: put.error ?? own.error,
  };
}
