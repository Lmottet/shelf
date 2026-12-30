import type { OwnLibraryItem } from '@shelf/contract/model';

import { authorNames } from '@/domain/edition/author-names';
import type { RecordedLoan } from '@/domain/library-item/take';
import { useTakeBook } from '@/features/library-item/use-take-book';

import { useAdded, type AddedBook } from './Added';

/** What the "just added" shelf holds of an item. */
export function addedBook(item: OwnLibraryItem, loan?: RecordedLoan): AddedBook {
  const { edition } = item;
  return {
    itemId: item.id,
    editionId: edition.id,
    title: edition.title,
    author: authorNames(edition.authors),
    cover: edition.cover_url,
    how: item.ownership,
    loan,
  };
}

/** The presses that put a book in your Library and on the "just added" shelf. `onAdded` runs once it is there. */
export function useAddBook(onAdded: () => void) {
  const { add } = useAdded();
  return useTakeBook((item, loan) => {
    add(addedBook(item, loan));
    onAdded();
  });
}

export type AddBook = ReturnType<typeof useAddBook>;
