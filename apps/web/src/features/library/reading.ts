import { useMutation, useQueryClient } from '@tanstack/react-query';

import { createReading, updateLibraryItem, updateReading } from '@shelf/contract';
import type { LengthChange, OwnLibraryItem } from '@shelf/contract/model';
import { libraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

import { lengthFields, today, useItemSaved } from './items';

export function isLengthUnknown({ edition }: OwnLibraryItem): boolean {
  return edition[lengthFields[edition.format]] == null;
}

/** A refusal may mean the list is out of date: read it again. */
export function useLibraryRefresh() {
  const queryClient = useQueryClient();
  return () => void queryClient.invalidateQueries({ queryKey: libraryKeys.all });
}

/** Starts a Reading dated today, filling the Length if given. */
export function useStartReading(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    mutationFn: (length?: LengthChange) => unwrap(createReading(item.id, { started_on: today(), length })),
    onSuccess: (reading, length) =>
      saved((held) => ({
        ...held,
        reading_status: 'reading',
        current_reading: reading,
        progress: null,
        edition: { ...held.edition, ...length },
      })),
    onError: useLibraryRefresh(),
  });
}

/** Finishes the Reading in progress, dated today. */
export function useFinishReading(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    mutationFn: (readingId: string) => unwrap(updateReading(item.id, readingId, { finished_on: today(), outcome: 'finished' })),
    onSuccess: (reading) => saved((held) => ({ ...held, reading_status: 'finished', current_reading: reading, progress: null })),
    onError: useLibraryRefresh(),
  });
}

export function useRating(item: OwnLibraryItem) {
  const saved = useItemSaved(item.id);
  return useMutation({
    // In the order they were picked: the last one picked is the one kept.
    scope: { id: `rating-${item.id}` },
    mutationFn: (rating: number) => unwrap(updateLibraryItem(item.id, { rating })),
    onSuccess: (_, rating) => saved((held) => ({ ...held, rating })),
    onError: useLibraryRefresh(),
  });
}
