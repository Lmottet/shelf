import type { OwnLibraryItem } from '@shelf/contract/model';

import { useTakeBook } from '@/features/library-item/use-take-book';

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

/** The presses that put a book in your Library and on the "just added" shelf. `onAdded` runs once it is there. */
export function useAddBook(onAdded: () => void) {
  const { add } = useAdded();
  return useTakeBook((item, lender) => {
    add(entry(item, lender));
    onAdded();
  });
}

export type AddBook = ReturnType<typeof useAddBook>;
