import { MutationCache, QueryCache, QueryClient } from '@tanstack/react-query';

import { queryDefaults } from '@shelf/shared';

import { reporting } from '@/libs/report';

const report = (error: unknown) => {
  reporting.reportError(error);
};

/**
 * The app's one query cache, with the retry policy both apps share. The Session clears it when it
 * ends. A query or a change that fails for good, retries included, is reported.
 */
export const queryClient = new QueryClient({
  defaultOptions: queryDefaults,
  queryCache: new QueryCache({ onError: report }),
  mutationCache: new MutationCache({ onError: report }),
});
