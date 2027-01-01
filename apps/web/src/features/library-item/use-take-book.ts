import type { Edition, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { latestPress } from '@/components/feedback/latest-press';
import { useOwnAsOwned } from '@/domain/library-item/queries';
import { useTakeEdition, type RecordedLoan } from '@/domain/library-item/take';

import { useAskLender } from './LenderAsk';

/** The presses that put a book in your Library. `onTaken` runs once it is there, with the Loan if one was recorded. */
export function useTakeBook(onTaken: (item: OwnLibraryItem, loan?: RecordedLoan) => void) {
  const put = useTakeEdition(useAskLender(), ({ item, loan }) => {
    onTaken(item, loan);
  });
  const own = useOwnAsOwned();

  return {
    add: (edition: Edition, how: Ownership) => {
      put.mutate({ edition, how });
    },
    /** "Got it" on the Wishlist, "I own it now" on a borrowed book. */
    ownIt: (itemId: string) => {
      own.mutate(itemId, {
        onSuccess: (item) => {
          onTaken(item);
        },
      });
    },
    isBusy: put.isPending || own.isPending,
    ...latestPress(put, own),
  };
}
