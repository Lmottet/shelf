import type { DataTag, QueryFunctionContext, QueryObserverOptions } from '@tanstack/query-core';

import type { Me } from '@shelf/contract';

import type { ApiError } from './api-error';

// Plain option objects typed with query-core: react-query's `queryOptions()` is an identity
// function, so apps can pass these to `useQuery` as they are, or wrap them to add options.

/** The cache key of the signed-in User (`GET /me`). Invalidate it after `PATCH /me`; clear the cache on sign-out. */
export const meQueryKey = ['me'] as const as DataTag<readonly ['me'], Me, ApiError>;

/**
 * Query options for the signed-in User. `fetchMe` is the app's configured call,
 * e.g. `(signal) => unwrap(me({ signal }))`; it receives the query's abort signal.
 */
export function meQueryOptions(fetchMe: (signal: AbortSignal) => Promise<Me>) {
  return {
    queryKey: meQueryKey,
    queryFn: ({ signal }: QueryFunctionContext<typeof meQueryKey>) => fetchMe(signal),
  } satisfies QueryObserverOptions<Me, ApiError, Me, Me, typeof meQueryKey>;
}
