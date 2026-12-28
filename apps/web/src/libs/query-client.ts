import { MutationCache, QueryCache, QueryClient } from '@tanstack/react-query';

import { queryDefaults } from '@shelf/shared';

import { reportError } from './report';

/**
 * A new client per app (and per test), with the retry policy both apps share. A query or a change
 * that fails for good, retries included, is reported.
 */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: queryDefaults,
    queryCache: new QueryCache({ onError: reportError }),
    mutationCache: new MutationCache({ onError: reportError }),
  });
}
