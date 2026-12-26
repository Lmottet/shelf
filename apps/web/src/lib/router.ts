import type { QueryClient } from '@tanstack/react-query';
import { createRouter, type RouterHistory } from '@tanstack/react-router';

import type { i18n } from 'i18next';

import { PageLoading } from '@/components/PageLoading';
import { routeTree } from '@/routeTree.gen';

import { endSessionOnUnauthorized } from './session';

/** What every route's `beforeLoad` and `loader` receive. */
export interface RouterContext {
  queryClient: QueryClient;
  i18n: i18n;
}

/**
 * The app's router (one per app, one per test). Tests pass a memory history. From now on a 401
 * from any request sends the User to /login (see `endSessionOnUnauthorized`).
 */
export function createAppRouter({ queryClient, i18n, history }: RouterContext & { history?: RouterHistory }) {
  const router = createRouter({
    routeTree,
    history,
    context: { queryClient, i18n } satisfies RouterContext,
    defaultPendingComponent: PageLoading,
    defaultPreload: 'intent',
    // Route loaders read through the query cache, which decides freshness.
    defaultPreloadStaleTime: 0,
    scrollRestoration: true,
  });
  endSessionOnUnauthorized(router, queryClient);
  return router;
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
