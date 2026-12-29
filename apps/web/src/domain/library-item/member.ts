import { useQuery } from '@tanstack/react-query';

import { listLibraryItemLoans, listLibraryItemProgressEntries, listLibraryItemQuotes, listLibraryItemReadings, viewLibrary } from '@shelf/contract';
import { memberLibraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

// Someone else's copy, read-only.

/** Without a Library named, nothing is asked. */
export function useMemberLibrary(libraryId: string | undefined) {
  return useQuery({
    queryKey: memberLibraryKeys.view(libraryId ?? ''),
    queryFn: ({ signal }) => unwrap(viewLibrary(libraryId ?? '', { signal })),
    enabled: libraryId !== undefined,
  });
}

export function useMemberReadings(libraryId: string, itemId: string) {
  return useQuery({
    queryKey: memberLibraryKeys.readings(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemReadings(libraryId, itemId, { signal })),
  });
}

export function useMemberProgress(libraryId: string, itemId: string, readingId: string) {
  return useQuery({
    queryKey: memberLibraryKeys.progress(libraryId, itemId, readingId),
    queryFn: ({ signal }) => unwrap(listLibraryItemProgressEntries(libraryId, itemId, readingId, { signal })),
  });
}

export function useMemberQuotes(libraryId: string, itemId: string) {
  return useQuery({
    queryKey: memberLibraryKeys.quotes(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemQuotes(libraryId, itemId, { signal })),
  });
}

export function useMemberLoans(libraryId: string, itemId: string) {
  return useQuery({
    queryKey: memberLibraryKeys.loans(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemLoans(libraryId, itemId, { signal })),
  });
}
