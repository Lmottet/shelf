import type { ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { ApiError, isNotFound } from '@shelf/shared';

import { LoadFailure } from './LoadFailure';
import { Loading } from './Loading';
import { NotFound } from './NotFound';

/** The API refuses an id that is none with a 400: nothing is there either. */
export const isNothingThere = (error: unknown) => isNotFound(error) || (error instanceof ApiError && error.status === 400);

/**
 * What `children` makes of a read, once it has answered. Until then a spinner; if it cannot be
 * read, "Try again", or the "not found" page when there is nothing there.
 */
export function Loaded<Data>({
  query,
  isOneThing = false,
  children,
}: Readonly<{ query: UseQueryResult<Data>; isOneThing?: boolean; children: (data: Data) => ReactNode }>) {
  if (query.isPending) return <Loading />;
  if (query.isLoadingError) {
    const isMissing = isOneThing ? isNothingThere(query.error) : isNotFound(query.error);
    return isMissing ? <NotFound /> : <LoadFailure error={query.error} onRetry={() => void query.refetch()} />;
  }
  return <>{children(query.data)}</>;
}
