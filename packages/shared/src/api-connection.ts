import type { DefaultOptions } from '@tanstack/query-core';

import { ApiError, createUnwrap, type Unwrap } from './api-error';

/** What the signed-in Session plugs into the connection. */
export interface SessionHooks {
  /** The Session token, sent as a bearer on every request; leave it out where a cookie carries the Session (web). */
  token?: () => string | undefined;
  /**
   * Called on a 401 that goes through `unwrap`: the Session has ended. Not called when the token
   * changed while the call was in flight: that answer is about a Session that is already gone.
   */
  onUnauthorized: (error: ApiError) => void;
}

/**
 * An app's one connection to the API, on top of `@shelf/contract`. The app passes `bearer` to the
 * contract's `configure()` once, at startup; its Session attaches later, and may change.
 */
export interface ApiConnection {
  /**
   * Turns a contract call into its data or a thrown `ApiError`; a 401 goes to the attached Session,
   * if it still holds the token it held when the call was passed in.
   */
  unwrap: Unwrap;
  /**
   * The same, but a 401 is only thrown: for calls whose 401 does not mean "the Session ended",
   * such as a sign-in refusal or signing out with a Session that is already gone.
   */
  unwrapQuiet: Unwrap;
  /** The attached Session's token, read by the contract on every request. */
  bearer: () => string | undefined;
  /** Attaches a Session, replacing any other; returns a function that detaches it. */
  attachSession: (hooks: SessionHooks) => () => void;
}

const detached: SessionHooks = { onUnauthorized: () => undefined };

export function createApiConnection(): ApiConnection {
  let session = detached;
  return {
    unwrap: (call) => {
      // The contract function has already run, in this same tick: this is the token it sent.
      const sent = session.token?.();
      return createUnwrap({
        onUnauthorized: (error) => {
          if (session.token?.() === sent) session.onUnauthorized(error);
        },
      })(call);
    },
    unwrapQuiet: createUnwrap({ onUnauthorized: () => undefined }),
    bearer: () => session.token?.(),
    attachSession(hooks) {
      session = hooks;
      return () => {
        if (session === hooks) session = detached;
      };
    },
  };
}

/** There is no such thing, or not for this User. */
export function isNotFound(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/** Whether an error means the Session is missing or ended. */
export function isUnauthorized(error: unknown): boolean {
  return error instanceof ApiError && error.status === 401;
}

/**
 * Whether a failed query is worth one more try: once, and only when the API may be waking up (no
 * response, or a 5xx). A 4xx answers the same on a retry, and a 401 must end the Session at once.
 */
export function shouldRetryQuery(failureCount: number, error: unknown): boolean {
  const isClientError = error instanceof ApiError && error.status !== undefined && error.status < 500;
  return !isClientError && failureCount < 1;
}

/** Both apps' QueryClient defaults: `new QueryClient({ defaultOptions: queryDefaults })`. */
export const queryDefaults = {
  queries: { retry: shouldRetryQuery },
  // A mutation is the User's own action: they decide whether to try again.
  mutations: { retry: false },
} satisfies DefaultOptions<ApiError>;
