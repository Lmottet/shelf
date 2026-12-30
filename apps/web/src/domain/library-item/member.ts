import { useQuery } from '@tanstack/react-query';

import {
  getLibraryBadges,
  getLibraryStats,
  listLibraries,
  listLibraryFinishedReadings,
  listLibraryItemLoans,
  listLibraryItemProgressEntries,
  listLibraryItemQuotes,
  listLibraryItemReadings,
  listLibraryItemSittings,
  listReadingNow,
  viewLibrary,
} from '@shelf/contract';
import { memberLibraryKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';

import { badgeSubjects, finishedSubjects, itemSubjects, quoteSubjects, readingSubjects, sittingSubjects, statsSubjects } from './subjects';

// Someone else's copy, read-only.

/** Every member's Library, yours included. */
export function useLibraries() {
  return useQuery({
    meta: { shows: ['user'] },
    queryKey: memberLibraryKeys.list(),
    queryFn: ({ signal }) => unwrap(listLibraries({ signal })),
  });
}

/** What the others are reading, the most recently active first. */
export function useReadingNow() {
  return useQuery({
    meta: { shows: ['user', 'library-item', 'reading', 'progress-entry', ...editionSubjects] },
    queryKey: memberLibraryKeys.readingNow(),
    queryFn: ({ signal }) => unwrap(listReadingNow({ signal })),
  });
}

const ofYear = (year: number | null) => (year === null ? undefined : { year });

export function useMemberStats(libraryId: string, year: number | null) {
  return useQuery({
    meta: { shows: [...statsSubjects] },
    queryKey: memberLibraryKeys.stats(libraryId, year),
    queryFn: ({ signal }) => unwrap(getLibraryStats(libraryId, ofYear(year), { signal })),
  });
}

export function useMemberFinished(libraryId: string, year: number | null) {
  return useQuery({
    meta: { shows: [...finishedSubjects] },
    queryKey: memberLibraryKeys.finished(libraryId, year),
    queryFn: ({ signal }) => unwrap(listLibraryFinishedReadings(libraryId, ofYear(year), { signal })),
  });
}

export function useMemberBadges(libraryId: string) {
  return useQuery({
    meta: { shows: [...badgeSubjects] },
    queryKey: memberLibraryKeys.badges(libraryId),
    queryFn: ({ signal }) => unwrap(getLibraryBadges(libraryId, { signal })),
  });
}

/** Without a Library named, nothing is asked. */
export function useMemberLibrary(libraryId: string | undefined) {
  return useQuery({
    meta: { shows: ['user', ...itemSubjects] },
    queryKey: memberLibraryKeys.view(libraryId ?? ''),
    queryFn: ({ signal }) => unwrap(viewLibrary(libraryId ?? '', { signal })),
    enabled: libraryId !== undefined,
  });
}

export function useMemberReadings(libraryId: string, itemId: string) {
  return useQuery({
    meta: { shows: [...readingSubjects] },
    queryKey: memberLibraryKeys.readings(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemReadings(libraryId, itemId, { signal })),
  });
}

export function useMemberProgress(libraryId: string, itemId: string, readingId: string) {
  return useQuery({
    meta: { shows: [...readingSubjects] },
    queryKey: memberLibraryKeys.progress(libraryId, itemId, readingId),
    queryFn: ({ signal }) => unwrap(listLibraryItemProgressEntries(libraryId, itemId, readingId, { signal })),
  });
}

export function useMemberQuotes(libraryId: string, itemId: string) {
  return useQuery({
    meta: { shows: [...quoteSubjects] },
    queryKey: memberLibraryKeys.quotes(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemQuotes(libraryId, itemId, { signal })),
  });
}

export function useMemberLoans(libraryId: string, itemId: string) {
  return useQuery({
    meta: { shows: ['loan', 'user'] },
    queryKey: memberLibraryKeys.loans(libraryId, itemId),
    queryFn: ({ signal }) => unwrap(listLibraryItemLoans(libraryId, itemId, { signal })),
  });
}

export function useMemberSittings(libraryId: string, itemId: string, readingId: string) {
  return useQuery({
    meta: { shows: sittingSubjects },
    queryKey: memberLibraryKeys.sittings(libraryId, itemId, readingId),
    queryFn: ({ signal }) => unwrap(listLibraryItemSittings(libraryId, itemId, readingId, { signal })),
  });
}
