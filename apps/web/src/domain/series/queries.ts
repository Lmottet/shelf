import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { createSeries, removeEditionSeries, searchSeries, setEditionSeries } from '@shelf/contract';
import type { SeriesPlace } from '@shelf/contract/model';
import { editionKeys, libraryKeys, seriesKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** The Series whose name holds a text. Blank asks nothing. */
export function useSeriesSearch(text: string) {
  return useQuery({
    queryKey: seriesKeys.search(text),
    queryFn: ({ signal }) => unwrap(searchSeries({ q: text }, { signal })),
    enabled: text !== '',
  });
}

/** An Edition shows its Series wherever it is listed: all of those are read again. */
function useSeriesChanged() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([queryClient.invalidateQueries({ queryKey: editionKeys.all }), queryClient.invalidateQueries({ queryKey: libraryKeys.all })]);
}

/** Puts a book in a Series, or changes its position there. `name` creates the Series first. */
export function useSetSeries(editionId: string) {
  return useMutation({
    mutationFn: async ({ seriesId, name = '', place }: { seriesId?: string; name?: string; place: SeriesPlace }) => {
      let id = seriesId;
      if (id === undefined) {
        const created = await unwrap(createSeries({ name }));
        id = created.id;
      }
      return unwrap(setEditionSeries(editionId, id, place));
    },
    onSettled: useSeriesChanged(),
  });
}

export function useRemoveSeries(editionId: string) {
  return useMutation({
    mutationFn: async (seriesId: string) => {
      await unwrap(removeEditionSeries(editionId, seriesId));
    },
    onSettled: useSeriesChanged(),
  });
}
