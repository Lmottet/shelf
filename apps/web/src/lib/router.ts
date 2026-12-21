import type { QueryClient } from '@tanstack/react-query';
import { createRouter, type RouterHistory } from '@tanstack/react-router';

import { NotFound } from '@/components/NotFound';
import { PageLoading } from '@/components/PageLoading';
import { routeTree } from '@/routeTree.gen';

/** What every route's `beforeLoad` and `loader` receive. */
export interface RouterContext {
  queryClient: QueryClient;
}

/** The app's router (one per app, one per test). Tests pass a memory history. */
export function createAppRouter({ queryClient, history }: { queryClient: QueryClient; history?: RouterHistory }) {
  return createRouter({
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
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
