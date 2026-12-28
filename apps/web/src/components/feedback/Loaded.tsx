import type { ReactNode } from 'react';

import type { UseQueryResult } from '@tanstack/react-query';

import { isNotFound } from '@shelf/shared';

import { LoadFailure } from './LoadFailure';
import { Loading } from './Loading';
import { NotFound } from './NotFound';

/**
 * What `children` makes of a read, once it has answered. Until then a spinner; if it cannot be
 * read, "Try again", or the "not found" page when there is nothing there.
 */
export function Loaded<Data>({ query, children }: Readonly<{ query: UseQueryResult<Data>; children: (data: Data) => ReactNode }>) {
  if (query.isPending) return <Loading />;
  if (query.isLoadingError) {
    return isNotFound(query.error) ? <NotFound /> : <LoadFailure error={query.error} onRetry={() => void query.refetch()} />;
  }
  return <>{children(query.data)}</>;
}
