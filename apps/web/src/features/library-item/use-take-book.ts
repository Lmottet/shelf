import { useMutation, useQueryClient } from '@tanstack/react-query';

import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { useAddItem, useOwnAsOwned } from '@/domain/library-item/queries';
import { borrowedQuery, useAddBorrowedItem } from '@/domain/loan/queries';

/** The presses that put a book in your Library. `onTaken` runs once it is there, with the member who lent it when known. */
export function useTakeBook(onTaken: (item: OwnLibraryItem, lender?: string) => void) {
  const queryClient = useQueryClient();
  const itemAdder = useAddItem();
  const borrowedAdder = useAddBorrowedItem();
  const own = useOwnAsOwned();

  const put = useMutation({
    mutationFn: async ({ edition, how }: { edition: Edition; how: Ownership }) => {
      if (how === 'borrowed') {
        // A member who recorded lending it to you is linked to, and nothing is asked.
        const loans = await queryClient.query({ ...borrowedQuery, staleTime: 0 });
        const loan = loans.find((other) => other.edition.id === edition.id && !other.returned_on && !other.borrowed_item_id);
        if (loan) return { item: await borrowedAdder.mutateAsync(loan.id), lender: loan.lender.display_name ?? undefined };
      }
      return { item: await itemAdder.mutateAsync({ edition_id: edition.id, ownership: how }) };
    },
    onSuccess: ({ item, lender }) => {
      onTaken(item, lender);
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
