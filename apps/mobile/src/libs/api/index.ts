import { configure } from '@shelf/contract';
import { createApiConnection } from '@shelf/shared';

/**
 * The one connection to the API. Screens call the generated `@shelf/contract` functions through
 * {@link unwrap}; nothing else talks to the API. The Session attaches its token and its "Session
 * ended" path to it (`connection.attachSession`); the contract reads the bearer synchronously on
 * every request, so the Session keeps its token in memory (SecureStore reads are async).
 */
export const connection = createApiConnection();

/**
 * Points the contract at the API, once, at startup. Mobile authenticates with a bearer token, never
 * cookies. The contract's own timeout already waits for an API that is waking up.
 */
export function connectApi(baseUrl: string): void {
  configure({ baseUrl, credentials: 'omit', bearer: connection.bearer });
}

/** Turns a contract call into its data or a thrown `ApiError`; every 401 goes to the attached Session. */
export const { unwrap } = connection;
