import '@testing-library/jest-dom/vitest';

import { cleanup, configure } from '@testing-library/react';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';

import { server } from './server';

// The first render of a file loads lazy route chunks; on a cold or busy machine that can pass the
// 1 s default, and 5 s on a slow CI runner, so `findBy*` and `waitFor` get more time. A test that passes
// still finishes as fast.
configure({ asyncUtilTimeout: 10_000 });

// A request no handler answers fails the test: every API call a screen makes must be declared.
beforeAll(() => {
  server.listen({ onUnhandledFrame: 'error' });
});

beforeEach(() => {
  // jsdom does not scroll; the router's scroll restoration calls this on every navigation.
  vi.spyOn(globalThis, 'scrollTo').mockImplementation(() => undefined);
  Element.prototype.scrollIntoView = () => undefined;
  // jsdom has neither, and Proxy, on every signed-in page, asks both: whether motion is reduced, and
  // whether he is in sight. Nothing ever is, so nothing moves unless a test says so.
  vi.stubGlobal('matchMedia', () => Object.assign(new EventTarget(), { matches: false }));
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      observe = () => undefined;
      disconnect = () => undefined;
    },
  );
  // Nor this one, which a Switch inside a form asks for its size.
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe = () => undefined;
      unobserve = () => undefined;
      disconnect = () => undefined;
    },
  );
});

afterEach(() => {
  cleanup();
  server.resetHandlers();
  localStorage.clear();
  sessionStorage.clear();
});

afterAll(() => {
  server.close();
});
