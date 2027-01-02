import { useQuery, type QueryClient } from '@tanstack/react-query';

import {
  getLibraryBadges,
  getLibraryStats,
  listLibraries,
  listLibraryFinishedReadings,
  listLibraryItemLoans,
  listLibraryItemQuotes,
  listReadingNow,
  viewLibrary,
} from '@shelf/contract';
import type { FinishedReading, LibraryView, PersonReading } from '@shelf/contract/model';
import { memberLibraryKeys, memberLibraryQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

import { ofYear } from './of-year';
import { badgeSubjects, finishedSubjects, itemSubjects, quoteSubjects, statsSubjects } from './subjects';

// Someone else's copy, read-only.

export const librariesQuery = {
  meta: { shows: ['user'] as const },
  queryKey: memberLibraryKeys.list(),
  queryFn: ({ signal }: { signal: AbortSignal }) => unwrap(listLibraries({ signal })),
};

/** Every member's Library, yours included. */
export function useLibraries() {
  return useQuery(librariesQuery);
}

/** What the others are reading, the most recently active first. */
export function useReadingNow() {
  return useQuery({
    meta: {
      shows: ['user', 'library-item', 'reading', 'progress-entry', ...editionSubjects],
      editions: (people: PersonReading[]) => people.flatMap((person) => person.books.map((book) => book.edition)),
    },
    queryKey: memberLibraryKeys.readingNow(),
    queryFn: ({ signal }) => unwrap(listReadingNow({ signal })),
  });
}

export function useMemberStats(libraryId: string, year: number | null) {
  return useQuery({
    meta: { shows: [...statsSubjects] },
    queryKey: memberLibraryKeys.stats(libraryId, year),
    queryFn: ({ signal }) => unwrap(getLibraryStats(libraryId, ofYear(year), { signal })),
  });
}

export function useMemberFinished(libraryId: string, year: number | null) {
  return useQuery({
    meta: { shows: [...finishedSubjects], editions: (readings: FinishedReading[]) => readings.map((one) => one.edition) },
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

const memberLibraryQuery = (libraryId: string) => ({
  ...memberLibraryQueryOptions(libraryId, (signal) => unwrap(viewLibrary(libraryId, { signal }))),
  meta: { shows: ['user', ...itemSubjects] as const, editions: (view: LibraryView) => view.items.map((item) => item.edition) },
});

/** Without a Library named, nothing is asked. */
export function useMemberLibrary(libraryId: string | undefined) {
  return useQuery({ ...memberLibraryQuery(libraryId ?? ''), enabled: libraryId !== undefined });
}

export function preloadMemberLibrary(queryClient: QueryClient, libraryId: string) {
  preload(queryClient, memberLibraryQuery(libraryId));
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
