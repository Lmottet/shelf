import '@testing-library/jest-dom/vitest';

import { cleanup, configure } from '@testing-library/react';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';

import { resetUnauthorizedHandler } from '@/lib/api';

import { server } from './server';

// The first render of a file loads lazy route chunks; on a cold or busy machine that can pass the
// 1 s default, so `findBy*` and `waitFor` get more time. A test that passes still finishes as fast.
configure({ asyncUtilTimeout: 5000 });

// A request no handler answers fails the test: every API call a screen makes must be declared.
beforeAll(() => {
  server.listen({ onUnhandledFrame: 'error' });
});

beforeEach(() => {
  // jsdom does not scroll; the router's scroll restoration calls this on every navigation.
  vi.spyOn(globalThis, 'scrollTo').mockImplementation(() => undefined);
});

afterEach(() => {
  cleanup();
  server.resetHandlers();
  resetUnauthorizedHandler();
  localStorage.clear();
  sessionStorage.clear();
});

afterAll(() => {
  server.close();
});
