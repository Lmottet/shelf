import { setupServer } from 'msw/node';

import { quietHome } from './home';
import { quietBook } from './member-pages';

/**
 * The fake API for every test. Declare what a test needs with `server.use(...)` and the builders in
 * `./api`. Home, where many tests pass, is answered with nothing to show unless a test says more,
 * and so is the one book that tests going through every member page open.
 */
export const server = setupServer(...quietHome(), ...quietBook());
