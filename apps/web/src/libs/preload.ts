import { noop, type QueryClient, type QueryExecuteOptions, type QueryKey } from '@tanstack/react-query';

import type { ApiError } from '@shelf/shared';

/**
 * Starts a read ahead of the page that shows it, from a route's loader. Never awaited, so navigation
 * is not held and the page says how the read went. Asks only for what is not cached: the page's own
 * hook decides whether what is cached is fresh enough.
 */
export function preload<Data, Key extends QueryKey>(queryClient: QueryClient, query: QueryExecuteOptions<Data, ApiError, Data, Data, Key>): void {
  // The query cache has already reported the failure.
  void queryClient.query({ ...query, staleTime: 'static' }).catch(noop);
}
