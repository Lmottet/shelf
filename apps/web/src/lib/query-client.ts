import { QueryClient } from '@tanstack/react-query';

import { ApiError } from '@shelf/shared';

/** A new client per app (and per test). */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: shouldRetry },
      mutations: { retry: false },
    },
  });
}

// Once, and only when the API may be waking up (no response, or a 5xx). A 4xx answers the same
// on a retry, and a 401 must reach /login at once.
function shouldRetry(failureCount: number, error: unknown): boolean {
  const isClientError = error instanceof ApiError && error.status !== undefined && error.status < 500;
  return !isClientError && failureCount < 1;
}
