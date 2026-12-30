import { useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';

import { createSeries, getSeries, removeEditionSeries, renameSeries, searchSeries, setEditionSeries } from '@shelf/contract';
import type { SeriesPage, SeriesPlace } from '@shelf/contract/model';
import { seriesKeys, seriesQueryOptions } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { preload } from '@/libs/preload';

/** The Series whose name holds a text. Blank asks nothing. */
export function useSeriesSearch(text: string) {
  return useQuery({
    meta: { shows: ['series'] },
    queryKey: seriesKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchSeries({ q: text }, { signal })),
    enabled: text !== '',
  });
}

/** Puts a book in a Series, or changes its position there. `name` creates the Series first. */
export function useSetSeries(editionId: string) {
  return useMutation({
    meta: { modifies: ['series'], awaited: true },
    mutationFn: async ({ seriesId, name = '', place }: { seriesId?: string; name?: string; place: SeriesPlace }) => {
      let id = seriesId;
      if (id === undefined) {
        const created = await unwrap(createSeries({ name }));
        id = created.id;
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
      await queryClient.cancelQueries({ queryKey: seriesKeys.detail(id) });
      queryClient.setQueryData<SeriesPage>(seriesKeys.detail(id), (held) => held && { ...held, name });
    },
  });
}
