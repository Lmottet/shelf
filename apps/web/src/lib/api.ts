import { configure } from '@shelf/contract';
import { createUnwrap, type ApiError } from '@shelf/shared';

import { env } from './env';

// Configured once, on first import of this module: every API call goes through `unwrap`, so
// nothing reaches the contract before this has run.
configure({
  baseUrl: env.VITE_API_URL,
  // The Session cookie lives on the API's host: send it on every cross-origin call.
  credentials: 'include',
  // The API host sleeps when idle and takes about a minute to wake; ky's default (10 s) would give up first.
  timeout: 90_000,
});

type UnauthorizedHandler = (error: ApiError) => void;
// Until the app sets one, a 401 is only the thrown ApiError.
const noHandler: UnauthorizedHandler = () => undefined;
const unauthorized: { handler: UnauthorizedHandler } = { handler: noHandler };

/**
 * Sets what a 401 from any call does (the app sends the User to /login). Returns a function that
 * puts the previous handler back.
 */
export function setUnauthorizedHandler(handler: UnauthorizedHandler): () => void {
  const previous = unauthorized.handler;
  unauthorized.handler = handler;
  return () => {
    unauthorized.handler = previous;
  };
}

/** Forgets the handler, e.g. between tests (src/test/setup.ts). */
export function resetUnauthorizedHandler(): void {
  unauthorized.handler = noHandler;
}

/**
 * Turns a contract call into its data or a thrown `ApiError`, e.g. `unwrap(me({ signal }))`.
 * The one way screens call the API.
 */
export const unwrap = createUnwrap({
  onUnauthorized: (error) => {
    unauthorized.handler(error);
  },
});
