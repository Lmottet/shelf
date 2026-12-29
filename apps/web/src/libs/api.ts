import { configure, healthz } from '@shelf/contract';
import { createApiConnection } from '@shelf/shared';

import { env } from './env';

/**
 * The app's one connection to the API. Screens call the generated contract functions through
 * `unwrap`; the Session (`./session`) attaches what a 401 means.
 */
export const connection = createApiConnection();

// Configured once, on first import of this module: every API call goes through `unwrap`, so
// nothing reaches the contract before this has run. The Session cookie lives on the API's host:
// send it on every cross-origin call. The contract's timeout already waits for a cold API.
configure({ baseUrl: env.VITE_API_URL, credentials: 'include' });

/** Turns a contract call into its data or a thrown `ApiError`, e.g. `unwrap(getMe({ signal }))`. */
export const { unwrap } = connection;

/** Resolves when the API answers `GET /healthz`, which needs no Session and no database. */
export const checkHealth = (signal: AbortSignal) => unwrap(healthz({ signal }));
