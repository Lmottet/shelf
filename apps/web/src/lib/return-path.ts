// Where a signed-out visitor was going. The API only returns to a few exact paths after Google
// (RETURN_PATHS in apps/api/src/auth/routes.rs), so the app keeps the full path itself, in this tab.

const storageKey = 'shelf.returnPath';

/** The paths the API accepts as `redirect` on /auth/google/start; anything else comes back to `/`. */
const apiReturnPaths: ReadonlySet<string> = new Set(['/', '/library', '/libraries', '/admin', '/settings']);

/**
 * A path on this origin that is safe to navigate to after sign-in, or undefined. Refuses other
 * origins (`//host`, `/\host`) and /login itself.
 */
export function safeReturnPath(value: unknown): string | undefined {
  if (typeof value !== 'string' || !value.startsWith('/') || value.startsWith('//') || value.startsWith('/\\')) return undefined;
  const pathname = value.split(/[?#]/, 1)[0] ?? '';
  return pathname === '/login' || pathname.startsWith('/login/') ? undefined : value;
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
