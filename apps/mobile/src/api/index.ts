import { configure } from '@shelf/contract';
import { createUnwrap, type ApiError } from '@shelf/shared';

/**
 * The one connection to the API. Screens call the generated `@shelf/contract` functions through
 * {@link unwrap}; nothing else talks to the API. The contract's `configure()` is module-global, so
 * it is called once, at startup ({@link connectApi}).
 *
 * The Session plugs in through {@link attachSession}: the contract reads the bearer synchronously
 * on every request, so the Session keeps its token in memory (SecureStore reads are async).
 */
export interface SessionHooks {
  /** The current Session token, or undefined when signed out. Read on every request. */
  token: () => string | undefined;
  /** Called on every 401 that goes through {@link unwrap}: the Session has ended. */
  onUnauthorized: (error: ApiError) => void;
}

const signedOut: SessionHooks = { token: () => undefined, onUnauthorized: () => {} };
let session = signedOut;

/** Points the contract at the API. Mobile authenticates with a bearer token, never cookies. */
export function connectApi(baseUrl: string): void {
  configure({ baseUrl, credentials: 'omit', bearer: () => session.token() });
}

/** Attaches the Session's token and its "Session ended" path; returns a function that detaches it. */
export function attachSession(hooks: SessionHooks): () => void {
  session = hooks;
  return () => {
    if (session === hooks) session = signedOut;
  };
}

/**
 * Turns a contract call into its data or a thrown `ApiError`; every 401 goes to the attached Session.
 * Calls whose 401 means something else (the sign-in exchange's refusal, logout with a revoked
 * token) need their own `createUnwrap` with a no-op `onUnauthorized`.
 */
export const unwrap = createUnwrap({ onUnauthorized: (error) => session.onUnauthorized(error) });
