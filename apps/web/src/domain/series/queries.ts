import { keepPreviousData, useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';

import {
  createSeries,
  deleteSeries,
  getSeries,
  listLookalikeSeries,
  mergeSeries,
  removeEditionSeries,
  renameSeries,
  searchSeries,
  setEditionSeries,
} from '@shelf/contract';
import type { SeriesPage, SeriesPlace } from '@shelf/contract/model';
import { seriesKeys, seriesQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { patchCached } from '@/libs/cache';
import { useForgetEntry } from '@/libs/forget-entry';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

/** The Series whose name holds a text. Blank asks nothing. */
export function useSeriesSearch(text: string, { keepsPrevious = false } = {}) {
  return useQuery({
    meta: { shows: ['series'] },
    queryKey: seriesKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchSeries({ q: text }, { signal })),
    enabled: text !== '',
    placeholderData: keepsPrevious ? keepPreviousData : undefined,
  });
}

/** A name as the API compares it: accents, case, spacing and the shape of an apostrophe aside. */
const comparable = (name: string) =>
  name
    .normalize('NFD')
    .replaceAll(/\p{Diacritic}/gu, '')
    .replaceAll('’', "'")
    .toLowerCase()
    .trim()
    .replaceAll(/\s+/g, ' ');

/** Whether two names are the one Series: a book put in the second goes into the first. */
export const isSameSeries = (a: string, b: string) => comparable(a) === comparable(b);

/** Puts a book in a Series, or changes its position there. `name` is the Series so named, created if there is none. */
export function useSetSeries(editionId: string) {
  return useMutation({
    meta: { modifies: ['series'], awaited: true },
    mutationFn: async ({ seriesId, name = '', place }: { seriesId?: string; name?: string; place: SeriesPlace }) => {
      // The API answers the Series that has the name, where there is one.
      let id = seriesId;
      if (id === undefined) {
        const series = await unwrap(createSeries({ name }));
        id = series.id;
      }
      return unwrap(setEditionSeries(editionId, id, place));
    },
  });
}

export function useRemoveSeries(editionId: string) {
  return useMutation({
    meta: { modifies: ['series'], awaited: true },
    mutationFn: async (seriesId: string) => {
      await unwrap(removeEditionSeries(editionId, seriesId));
    },
  });
}

const seriesQuery = (id: string) => ({
  ...seriesQueryOptions(id, (signal) => unwrap(getSeries(id, undefined, { signal }))),
  meta: {
    shows: ['library-item', ...editionSubjects] as const,
    editions: (series: SeriesPage) => series.rows.flatMap((row) => row.editions.map((one) => one.edition)),
  },
});

/** A Series and its books in reading order, in every language. */
export function useSeries(id: string) {
  return useQuery(seriesQuery(id));
}

export function preloadSeries(queryClient: QueryClient, id: string) {
  preload(queryClient, seriesQuery(id));
}

/** Renames a Series for everyone. The new name shows at once, then wherever it is listed is read again. */
export function useRenameSeries(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    meta: { modifies: ['series'] },
    mutationFn: (name: string) => unwrap(renameSeries(id, { name })),
    onSuccess: async ({ name }) => {
      await patchCached(queryClient, seriesKeys.detail(id), (held) => ({ ...held, name }));
    },
  });
}

const useForgetSeries = (id: string) => useForgetEntry(id, { lists: seriesKeys.searches(), detail: seriesKeys.detail(id) });

/** Moves this Series' books into `into`, which stays. */
export function useMergeSeries(id: string, leave: (into: string) => Promise<unknown>) {
  const forget = useForgetSeries(id);
  return useMutation({
    meta: { modifies: ['series'] },
    mutationFn: (into: string) => unwrap(mergeSeries(id, { into })),
    onSuccess: (survivor) => forget(() => leave(survivor.id)),
  });
}

/** Deletes a Series; its books stay. */
export function useDeleteSeries(id: string, leave: () => Promise<unknown>) {
  const forget = useForgetSeries(id);
  return useMutation({
    meta: { modifies: ['series'] },
    mutationFn: async () => {
      await unwrap(deleteSeries(id));
    },
    onSuccess: () => forget(leave),
  });
}

/** Those whose names read alike, for an Admin to merge. */
export function useSeriesLookalikes() {
  return useQuery({
    // Their book counts too: a book moved between two shows.
    meta: { shows: ['series', 'edition'] },
    queryKey: seriesKeys.lookalikes(),
    queryFn: ({ signal }) => unwrap(listLookalikeSeries({ signal })),
  });
}
