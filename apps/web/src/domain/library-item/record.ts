import { useMutation, useQuery } from '@tanstack/react-query';

import {
  addProgressEntry,
  addQuote,
  applyTag,
  createReading,
  detachTag,
  listItemQuotes,
  listOwnQuotes,
  listProgressEntries,
  listReadings,
  removeProgressEntry,
  removeQuote,
  removeReading,
  updateLibraryItem,
  updateProgressEntry,
  updateQuote,
  updateReading,
} from '@shelf/contract';
import type {
  NewProgressEntry,
  NewQuote,
  NewReading,
  Ownership,
  OwnLibraryItem,
  QuoteWithEdition,
  UpdateProgressEntry,
  UpdateQuote,
  UpdateReading,
} from '@shelf/contract/model';
import { libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects, type Subject } from '@/libs/invalidation';

import { quoteSubjects, readingSubjects } from './subjects';

// What you record on one of your items: Readings, progress, Quotes, notes, Tags and ownership.

export function useReadings(itemId: string) {
  return useQuery({
    meta: { shows: readingSubjects },
    queryKey: libraryKeys.readings(itemId),
    queryFn: ({ signal }) => unwrap(listReadings(itemId, { signal })),
  });
}

export function useProgressEntries(itemId: string, readingId: string) {
  return useQuery({
    meta: { shows: readingSubjects },
    queryKey: libraryKeys.progress(itemId, readingId),
    queryFn: ({ signal }) => unwrap(listProgressEntries(itemId, readingId, { signal })),
  });
}

export function useOwnQuotes() {
  return useQuery({
    meta: {
      shows: [...quoteSubjects, ...editionSubjects],
      editions: (quotes: QuoteWithEdition[]) => quotes.map((quote) => quote.edition),
    },
    queryKey: libraryKeys.ownQuotes(),
    queryFn: ({ signal }) => unwrap(listOwnQuotes({ signal })),
  });
}

export function useQuotes(itemId: string) {
  return useQuery({
    meta: { shows: quoteSubjects },
    queryKey: libraryKeys.quotes(itemId),
    queryFn: ({ signal }) => unwrap(listItemQuotes(itemId, { signal })),
  });
}

/** A change to what one item records. */
function useRecord<Variables, Result>(modifies: readonly Subject[], mutationFn: (variables: Variables) => Promise<Result>, scope?: string) {
  return useMutation({
    // Waited for, so that what was saved is on screen when the form closes.
    meta: { modifies, awaited: true },
    scope: scope === undefined ? undefined : { id: scope },
    mutationFn,
  });
}

export const useAddReading = (itemId: string) => useRecord(['reading', 'edition'], (reading: NewReading) => unwrap(createReading(itemId, reading)));

export const useChangeReading = (itemId: string) =>
  // Ending a Reading stops its timer and may log the end of the book.
  useRecord(['reading', 'sitting', 'progress-entry'], ({ readingId, change }: { readingId: string; change: UpdateReading }) =>
    unwrap(updateReading(itemId, readingId, change)),
  );

export const useRemoveReading = (itemId: string) =>
  useRecord(['reading', 'progress-entry'], (readingId: string) => unwrap(removeReading(itemId, readingId)));

export const useAddEntry = (itemId: string, readingId: string) =>
  useRecord(['progress-entry'], (entry: NewProgressEntry) => unwrap(addProgressEntry(itemId, readingId, entry)));

export const useChangeEntry = (itemId: string, readingId: string) =>
  useRecord(['progress-entry'], ({ entryId, change }: { entryId: string; change: UpdateProgressEntry }) =>
    unwrap(updateProgressEntry(itemId, readingId, entryId, change)),
  );

export const useRemoveEntry = (itemId: string, readingId: string) =>
  useRecord(['progress-entry'], (entryId: string) => unwrap(removeProgressEntry(itemId, readingId, entryId)));

export const useAddQuote = (itemId: string) => useRecord(['quote'], (quote: NewQuote) => unwrap(addQuote(itemId, quote)));

export const useChangeQuote = (itemId: string) =>
  useRecord(['quote'], ({ quoteId, change }: { quoteId: string; change: UpdateQuote }) => unwrap(updateQuote(itemId, quoteId, change)));

export const useRemoveQuote = (itemId: string) => useRecord(['quote'], (quoteId: string) => unwrap(removeQuote(itemId, quoteId)));

export const useSaveNotes = (itemId: string) => useRecord(['library-item'], (notes: string | null) => unwrap(updateLibraryItem(itemId, { notes })));

/** Clears your rating. */
export const useClearRating = (itemId: string) =>
  useRecord(['library-item'], () => unwrap(updateLibraryItem(itemId, { rating: null })), `rating-${itemId}`);

export const useSetOwnership = (itemId: string) =>
  useRecord(['library-item'], (ownership: Ownership) => unwrap(updateLibraryItem(itemId, { ownership })));

/** Attaches or detaches one Tag, in the order pressed. */
export const useToggleTag = (item: OwnLibraryItem) =>
  useRecord(
    ['library-item'],
    async ({ tagId, attached }: { tagId: string; attached: boolean }) => {
      await (attached ? unwrap(applyTag(item.id, tagId)) : unwrap(detachTag(item.id, tagId)));
    },
    `tags-${item.id}`,
  );
