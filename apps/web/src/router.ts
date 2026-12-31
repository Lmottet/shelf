import type { QueryClient } from '@tanstack/react-query';
import { createRouter, type RouterHistory } from '@tanstack/react-router';

import type { i18n } from 'i18next';

import { ErrorScreen } from '@/components/feedback/ErrorScreen';
import { PageLoading } from '@/components/feedback/PageLoading';
import { routeTree } from '@/routeTree.gen';

import '@/translations';

import { reportError, reportsAbout } from './libs/report';
import { endSessionOnUnauthorized, ShelfUnreachableError } from './libs/session/session';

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
    // A screen that crashes: said plainly, and reported.
    defaultErrorComponent: ErrorScreen,
    // "Can't reach Shelf" is not one: the query cache has already handed over what `GET /me` answered,
    // which says whether that is worth a report.
    defaultOnCatch: (error: unknown) => {
      if (!(error instanceof ShelfUnreachableError)) reportError(error);
    },
    // Route loaders read through the query cache, which decides freshness.
    defaultPreloadStaleTime: 0,
    scrollRestoration: true,
  });
  endSessionOnUnauthorized(router, queryClient);
  reportsAbout(router, queryClient);
  return router;
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
