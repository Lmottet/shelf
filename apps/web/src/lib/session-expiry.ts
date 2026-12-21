import type { QueryClient } from '@tanstack/react-query';
import type { AnyRouter } from '@tanstack/react-router';

import { meKeys } from '@shelf/shared';

import { setUnauthorizedHandler } from './api';

/**
 * What a 401 from any request means in this app: the Session expired or was revoked. The app
 * forgets every cached answer and sends the User to /login, to come back here once signed in.
 * Returns a function that undoes it.
 */
export function signOutOnUnauthorized(router: AnyRouter, queryClient: QueryClient): () => void {
  return setUnauthorizedHandler(() => {
    // Nobody was signed in yet: the signed-in guard is finding out and redirects itself, and
    // /login expects a 401 from its "already signed in?" check.
    const wasSignedIn = queryClient.getQueryData(meKeys.detail()) !== undefined;
    if (!wasSignedIn || router.latestLocation.pathname === '/login') return;
    queryClient.clear();
    void router.navigate({ to: '/login', search: { redirect: router.latestLocation.href }, replace: true });
  });
}
