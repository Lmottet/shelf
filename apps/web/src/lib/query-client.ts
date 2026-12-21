import { QueryClient } from '@tanstack/react-query';

import { queryDefaults } from '@shelf/shared';

/** A new client per app (and per test), with the retry policy both apps share. */
export function createQueryClient(): QueryClient {
  return new QueryClient({ defaultOptions: queryDefaults });
}
