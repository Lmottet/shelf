import type { QueryClient } from '@tanstack/react-query';
import { createRouter, type RouterHistory } from '@tanstack/react-router';

import { NotFound } from '@/components/NotFound';
import { PageLoading } from '@/components/PageLoading';
import { routeTree } from '@/routeTree.gen';

import { signOutOnUnauthorized } from './session-expiry';

/** What every route's `beforeLoad` and `loader` receive. */
export interface RouterContext {
  queryClient: QueryClient;
}

/**
 * The app's router (one per app, one per test). Tests pass a memory history. From now on a 401
 * from any request sends the User to /login (see `signOutOnUnauthorized`).
 */
export function createAppRouter({ queryClient, history }: { queryClient: QueryClient; history?: RouterHistory }) {
  const router = createRouter({
    routeTree,
    history,
    context: { queryClient } satisfies RouterContext,
    defaultNotFoundComponent: NotFound,
    defaultPendingComponent: PageLoading,
    defaultPreload: 'intent',
    // Route loaders read through the query cache, which decides freshness.
    defaultPreloadStaleTime: 0,
    scrollRestoration: true,
  });
  signOutOnUnauthorized(router, queryClient);
  return router;
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
