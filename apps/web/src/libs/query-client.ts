import { MutationCache, QueryCache, QueryClient } from '@tanstack/react-query';

import { queryDefaults } from '@shelf/shared';

import { invalidateModified } from './invalidation';
import { reportError } from './report';

/**
 * A new client per app (and per test), with the retry policy both apps share. A query or a change
 * that fails for good, retries included, is reported.
 *
 * After a change, refused or not, what shows its subjects is invalidated (`./invalidation`). Once it
 * is settled: a change's own `onSuccess` cancels reads to show what it saved, and would cancel these.
 */
export function createQueryClient(): QueryClient {
  const queryClient: QueryClient = new QueryClient({
    defaultOptions: { ...queryDefaults, queries: { ...queryDefaults.queries, staleTime: 30_000 } },
    queryCache: new QueryCache({ onError: reportError }),
    mutationCache: new MutationCache({
      onError: reportError,
      onSettled: (_data, _error, _variables, _onMutateResult, mutation) => invalidateModified(queryClient, mutation.meta),
    }),
  });
  return queryClient;
}
