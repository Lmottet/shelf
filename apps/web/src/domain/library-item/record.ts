import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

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
  UpdateProgressEntry,
  UpdateQuote,
  UpdateReading,
} from '@shelf/contract/model';
import { libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

// What you record on one of your items: Readings, progress, Quotes, notes, Tags and ownership.

export function useReadings(itemId: string) {
  return useQuery({ queryKey: libraryKeys.readings(itemId), queryFn: ({ signal }) => unwrap(listReadings(itemId, { signal })) });
}

export function useProgressEntries(itemId: string, readingId: string) {
  return useQuery({
    queryKey: libraryKeys.progress(itemId, readingId),
    queryFn: ({ signal }) => unwrap(listProgressEntries(itemId, readingId, { signal })),
  });
}

export function useOwnQuotes() {
  return useQuery({ queryKey: libraryKeys.ownQuotes(), queryFn: ({ signal }) => unwrap(listOwnQuotes({ signal })) });
}

export function useQuotes(itemId: string) {
  return useQuery({ queryKey: libraryKeys.quotes(itemId), queryFn: ({ signal }) => unwrap(listItemQuotes(itemId, { signal })) });
}

/** Every change here can move the item's status or progress: all of your Library is read again. */
function useRecord<Variables, Result>(mutationFn: (variables: Variables) => Promise<Result>, scope?: string) {
  const queryClient = useQueryClient();
  return useMutation({
    scope: scope === undefined ? undefined : { id: scope },
    mutationFn,
    // Waited for, so that what was saved is on screen when the form closes. A refusal may mean it is out of date.
    onSettled: () => queryClient.invalidateQueries({ queryKey: libraryKeys.all }),
  });
}

export const useAddReading = (itemId: string) => useRecord((reading: NewReading) => unwrap(createReading(itemId, reading)));

export const useChangeReading = (itemId: string) =>
  useRecord(({ readingId, change }: { readingId: string; change: UpdateReading }) => unwrap(updateReading(itemId, readingId, change)));

export const useRemoveReading = (itemId: string) => useRecord((readingId: string) => unwrap(removeReading(itemId, readingId)));

export const useAddEntry = (itemId: string, readingId: string) =>
  useRecord((entry: NewProgressEntry) => unwrap(addProgressEntry(itemId, readingId, entry)));

export const useChangeEntry = (itemId: string, readingId: string) =>
  useRecord(({ entryId, change }: { entryId: string; change: UpdateProgressEntry }) =>
    unwrap(updateProgressEntry(itemId, readingId, entryId, change)),
  );

export const useRemoveEntry = (itemId: string, readingId: string) =>
  useRecord((entryId: string) => unwrap(removeProgressEntry(itemId, readingId, entryId)));

export const useAddQuote = (itemId: string) => useRecord((quote: NewQuote) => unwrap(addQuote(itemId, quote)));

export const useChangeQuote = (itemId: string) =>
  useRecord(({ quoteId, change }: { quoteId: string; change: UpdateQuote }) => unwrap(updateQuote(itemId, quoteId, change)));

export const useRemoveQuote = (itemId: string) => useRecord((quoteId: string) => unwrap(removeQuote(itemId, quoteId)));

export const useSaveNotes = (itemId: string) => useRecord((notes: string | null) => unwrap(updateLibraryItem(itemId, { notes })));

/** Clears your rating. */
export const useClearRating = (itemId: string) => useRecord(() => unwrap(updateLibraryItem(itemId, { rating: null })), `rating-${itemId}`);

export const useSetOwnership = (itemId: string) => useRecord((ownership: Ownership) => unwrap(updateLibraryItem(itemId, { ownership })));

/** Attaches or detaches one Tag, in the order pressed. */
export const useToggleTag = (item: OwnLibraryItem) =>
  useRecord(async ({ tagId, attached }: { tagId: string; attached: boolean }) => {
    await (attached ? unwrap(applyTag(item.id, tagId)) : unwrap(detachTag(item.id, tagId)));
  }, `tags-${item.id}`);
