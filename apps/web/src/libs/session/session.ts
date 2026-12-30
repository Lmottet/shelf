import { CancelledError, type QueryClient } from '@tanstack/react-query';
import { redirect, type AnyRouter, type ParsedLocation } from '@tanstack/react-router';

import type { i18n } from 'i18next';

import { getMe, logout, logoutAll, type Me } from '@shelf/contract';
import { isDisplayNameMissing, isUnauthorized, meKeys, meQueryOptions } from '@shelf/shared';

import { connection, unwrap } from '@/libs/api';
import { forgetMember, rememberMember } from '@/libs/cookies/member-marker';
import { chooseLanguage } from '@/libs/i18n';
import { rememberReturnPath, takeReturnPath } from '@/utils/return-path';

// The Session: who is signed in, what a signed-in page needs first, and how the Session ends.
// The cookie itself is the API's; this module decides what the app does about it.

/**
 * The signed-in User (`GET /me`), the one query every screen shares for it. Asked even when the
 * browser says it is offline: paused, the query would never fail and the page would load for ever.
 * Kept for the whole Session, though hardly any screen observes it: without it a failed request
 * would turn the app into "can't reach Shelf", and a 401 would pass for "nobody was signed in".
 *
 * No change asks it again, since a late answer could undo a language switched meanwhile: every
 * change to the User writes its answer into the cache.
 */
export const meQuery = {
  ...meQueryOptions((signal) => unwrap(getMe({ signal }))),
  meta: { shows: [] },
  networkMode: 'always' as const,
  gcTime: Infinity,
};

/** Finding out who is signed in failed for another reason than "nobody": an outage, no network. */
export class ShelfUnreachableError extends Error {
  constructor(cause: unknown) {
    super('could not find out who is signed in', { cause });
    this.name = 'ShelfUnreachableError';
  }
}

/**
 * Asks `GET /me` once more, leaving the screen as it is. True once the API has said who is signed
 * in, or that nobody is: the guard can then run again.
 */
export async function canTellWhoIsSignedIn(queryClient: QueryClient): Promise<boolean> {
  try {
    await queryClient.query({ ...meQuery, staleTime: 0, retry: false });
    return true;
  } catch (error) {
    return isUnauthorized(error);
  }
}

/**
 * Ends the Session in this app: forgets every cached answer (the next person on this browser sees
 * nothing) and shows /login, coming back to `returnTo` once signed in again.
 */
export async function endSession(router: AnyRouter, queryClient: QueryClient, returnTo?: string): Promise<void> {
  queryClient.clear();
  // Without `returnTo` the User signed out: nothing is left to save to, so no page asks before leaving.
  await router.navigate({
    to: '/login',
    search: returnTo === undefined ? {} : { redirect: returnTo },
    replace: true,
    ignoreBlocker: returnTo === undefined,
  });
}

/** Revokes every Session of the User, this one included. A 401 ends this one like any other. */
export async function revokeAllSessions(): Promise<void> {
  await unwrap(logoutAll());
  forgetMember();
}

/**
 * From now on, a 401 from any request means the Session expired or was revoked: it ends, keeping
 * the current page to come back to. Returns a function that stops this.
 */
export function endSessionOnUnauthorized(router: AnyRouter, queryClient: QueryClient): () => void {
  return connection.attachSession({
    onUnauthorized: () => {
      // Nobody was signed in yet: the signed-in guard is finding out and redirects itself, and
      // /login expects a 401 from its "already signed in?" check.
      const wasSignedIn = queryClient.getQueryData(meKeys.detail()) !== undefined;
      if (!wasSignedIn || router.latestLocation.pathname === '/login') return;
      void endSession(router, queryClient, router.latestLocation.href);
    },
  });
}

/** What a route's `beforeLoad` knows. */
interface GuardContext {
  queryClient: QueryClient;
  i18n: i18n;
  location: ParsedLocation;
  preload: boolean;
}

/**
 * The signed-in User for a page under `/_authenticated`, or a redirect: to /login without a
 * Session, to the display-name step until the User has a display name, then once to the page
 * they were going to before signing in. When the API cannot say who is signed in, throws a
 * `ShelfUnreachableError`, which the route shows as "can't reach Shelf".
 *
 * Also puts Me's language on screen, over the browser's. Not before the User has a display name:
 * until then it is only the API's default, and the step saves the one on screen.
 */
export async function requireSignedIn({ queryClient, i18n, location, preload }: GuardContext): Promise<Me> {
  let signedIn: Me;
  try {
    // From the cache once loaded, so navigating costs no request; what `PATCH /me` answers goes
    // into the cache.
    signedIn = await queryClient.query({ ...meQuery, staleTime: Infinity });
  } catch (error) {
    // Cancelled: a 401 ended the Session meanwhile and cleared the cache under this query.
    if (!isUnauthorized(error) && !(error instanceof CancelledError)) throw new ShelfUnreachableError(error);
    // No Session: the User signs in, then comes back here.
    throw redirect({ to: '/login', search: { redirect: location.href }, replace: true });
  }

  // So `/` serves this browser the app from now on, not the blog.
  rememberMember();

  if (!preload && !isDisplayNameMissing(signedIn)) chooseLanguage(i18n, signedIn.language);

  // A User picks a display name before anything else. The step sits under this route, so on it
  // neither send them there again nor use the return path: saving the name continues to it.
  const isOnDisplayNameStep = location.pathname === '/display-name';
  if (!isOnDisplayNameStep && isDisplayNameMissing(signedIn)) {
    // Where they were going: a path kept from before Google, else this one.
    if (!preload) rememberReturnPath(takeReturnPath() ?? location.href);
    throw redirect({ to: '/display-name', replace: true });
  }

  if (!preload && !isOnDisplayNameStep) {
    const returnPath = takeReturnPath();
    if (returnPath !== undefined && returnPath !== location.href) throw redirect({ href: returnPath, replace: true });
  }

  return signedIn;
}

/**
 * Revokes the Session on the API, which also clears its cookie. A 401 means it had already ended:
 * signed out all the same, and quietly, so it is not also taken for an expiry.
 */
export async function revokeSession(): Promise<void> {
  try {
    await connection.unwrapQuiet(logout());
  } catch (error) {
    if (!isUnauthorized(error)) throw error;
  }
  forgetMember();
}
