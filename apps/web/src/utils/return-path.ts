// Where a signed-out visitor was going. The API only returns to a few exact paths after Google
// (RETURN_PATHS in apps/api/src/auth/routes.rs), so the app keeps the full path itself, in this tab.

const storageKey = 'shelf.returnPath';

/**
 * The paths the API accepts as `redirect` on /auth/google/start; anything else comes back to `/`.
 * A copy of RETURN_PATHS in apps/api/src/auth/routes.rs; return-path.test.ts fails when they differ.
 */
export const apiReturnPaths: ReadonlySet<string> = new Set(['/', '/library', '/library/add', '/circle', '/meetings', '/stats', '/profile', '/admin']);

/**
 * A path on this origin that is safe to navigate to after sign-in, or undefined. Parsed as a URL,
 * as the browser would (which drops tabs and newlines, so `/\t/host` means `//host`): anything on
 * another origin, and /login itself, is refused.
 */
export function safeReturnPath(value: unknown): string | undefined {
  if (typeof value !== 'string' || !value.startsWith('/')) return undefined;
  const { origin } = globalThis.location;
  let url: URL;
  try {
    url = new URL(value, origin);
  } catch {
    return undefined;
  }
  const isElsewhere = url.origin !== origin || url.pathname === '/login' || url.pathname.startsWith('/login/');
  return isElsewhere ? undefined : url.pathname + url.search + url.hash;
}

/** What to send as `redirect` to the API: the path itself when the API accepts it, else `/`. */
export function apiReturnPath(path: string | undefined): string {
  return path !== undefined && apiReturnPaths.has(path) ? path : '/';
}

/** Remembers where to go once signed in. */
export function rememberReturnPath(path: string): void {
  sessionStorage.setItem(storageKey, path);
}

/** Where to go now that the User is signed in, once: reading it forgets it. */
export function takeReturnPath(): string | undefined {
  const path = safeReturnPath(sessionStorage.getItem(storageKey));
  sessionStorage.removeItem(storageKey);
  return path;
}

/** Forgets any remembered path, e.g. from a sign-in the visitor gave up on. */
export function forgetReturnPath(): void {
  sessionStorage.removeItem(storageKey);
}
