import type { DataTag, QueryFunctionContext, QueryObserverOptions } from '@tanstack/query-core';

import type { Me } from '@shelf/contract/model';

import type { ApiError } from './api-error';

// Plain option objects typed with query-core: react-query's `queryOptions()` is an identity
// function, so apps can pass these to `useQuery` as they are, or wrap them to add options.

type MeDetailKey = DataTag<readonly ['me', 'detail'], Me, ApiError>;

/** Cache keys for the signed-in User. Clear the whole cache on sign-out. */
export const meKeys = {
  /** Prefix of every query about the signed-in User: invalidate it after `PATCH /me`. */
  all: ['me'] as const,
  /** The signed-in User (`GET /me`); `getQueryData` on it is typed as `Me`. */
  detail: () => [...meKeys.all, 'detail'] as const as MeDetailKey,
};

/**
 * Query options for the signed-in User. `fetchMe` is the app's configured call,
 * e.g. `(signal) => unwrap(getMe({ signal }))`; it receives the query's abort signal.
 */
export function meQueryOptions(fetchMe: (signal: AbortSignal) => Promise<Me>) {
  return {
    queryKey: meKeys.detail(),
    queryFn: ({ signal }: QueryFunctionContext<MeDetailKey>) => fetchMe(signal),
  } satisfies QueryObserverOptions<Me, ApiError, Me, Me, MeDetailKey>;
}
