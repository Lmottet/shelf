import { useQueryClient, type QueryKey } from '@tanstack/react-query';

/**
 * Takes a deleted or merged entry out of what is cached. Its page is left first: it would not find
 * itself in a cache already without it.
 */
export function useForgetEntry(id: string, keys: { lists: QueryKey; detail: QueryKey }) {
  const queryClient = useQueryClient();
  const lists = { queryKey: keys.lists };
  return async (leave: () => Promise<unknown>) => {
    await queryClient.cancelQueries(lists);
    await leave();
    queryClient.setQueriesData<{ id: string }[]>(lists, (held) => held?.filter((entry) => entry.id !== id));
    queryClient.removeQueries({ queryKey: keys.detail });
  };
}
