import { setupServer } from 'msw/node';

/** The fake API for every test. Declare what a test needs with `server.use(...)` and the builders in `./api`. */
export const server = setupServer();
