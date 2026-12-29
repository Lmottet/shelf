import { useMutation, useQueryClient } from '@tanstack/react-query';

import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { useAddItem, useOwnAsOwned } from '@/domain/library-item/queries';
import { borrowedQuery, useAddBorrowedItem } from '@/domain/loan/queries';

import { useAdded, type AddedBook } from './Added';

function entry(item: OwnLibraryItem, lender?: string): AddedBook {
  const { edition } = item;
  return {
    itemId: item.id,
    editionId: edition.id,
    title: edition.title,
    author: edition.authors.map((author) => author.name).join(', '),
    cover: edition.cover_url,
    how: item.ownership,
    lender,
  };
}

/** The presses that put a book in your Library. `onAdded` runs once it is there. */
export function useAddBook(onAdded: () => void) {
  const queryClient = useQueryClient();
  const { add } = useAdded();
  const itemAdder = useAddItem();
  const borrowedAdder = useAddBorrowedItem();
  const own = useOwnAsOwned();
  const done = (item: OwnLibraryItem, lender?: string) => {
    add(entry(item, lender));
    onAdded();
  };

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
      done(item, lender);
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
      own.mutate(itemId, { onSuccess: done });
    },
    isBusy: put.isPending || own.isPending,
    error: put.error ?? own.error,
  };
}

export type AddBook = ReturnType<typeof useAddBook>;
