import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { createSeries, getSeries, removeEditionSeries, renameSeries, searchSeries, setEditionSeries } from '@shelf/contract';
import type { SeriesPage, SeriesPlace } from '@shelf/contract/model';
import { editionKeys, libraryKeys, meetingKeys, seriesKeys } from '@shelf/shared';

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

/** A Series and its books in reading order, in every language. */
export function useSeries(id: string) {
  return useQuery({ queryKey: seriesKeys.detail(id), queryFn: ({ signal }) => unwrap(getSeries(id, undefined, { signal })) });
}

/** Renames a Series for everyone. The new name shows at once, then wherever it is listed is read again. */
export function useRenameSeries(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => unwrap(renameSeries(id, { name })),
    onSuccess: async ({ name }) => {
      await queryClient.cancelQueries({ queryKey: seriesKeys.detail(id) });
      queryClient.setQueryData<SeriesPage>(seriesKeys.detail(id), (held) => held && { ...held, name });
      for (const queryKey of [seriesKeys.all, editionKeys.all, libraryKeys.all, meetingKeys.all]) {
        void queryClient.invalidateQueries({ queryKey });
      }
    },
  });
}
