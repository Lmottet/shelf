import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { getMe } from '@shelf/contract';
import { meKeys } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { meQuery } from '@/libs/session/session';
import { aMe, aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

describe('a Session that expires while the User is signed in', () => {
  it('sends the User to /login on the next request, forgetting cached data and keeping the path', async () => {
    server.use(meHandler(aMe({ language: 'en' })));
    const { router, queryClient } = renderApp('/?shelf=2', { languages: ['en'] });
    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();

    // The Session is revoked elsewhere; the next request any screen makes gets a 401.
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    // Clearing the cache cancels the failed query itself.
    await expect(queryClient.query({ ...meQuery, staleTime: 0 })).rejects.toThrow();

    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login');
    });
    expect(router.state.location.search).toEqual({ redirect: '/?shelf=2' });
    expect(queryClient.getQueryData(meKeys.detail())).toBeUndefined();
  });

  it('also when the 401 comes while a signed-in page loads', async () => {
    server.use(meHandler(aMe({ language: 'en' })));
    const { router, queryClient } = renderApp('/', { languages: ['en'] });
    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();

    server.use(meHandler(aProblem(401, 'unauthenticated')));
    await queryClient.invalidateQueries({ queryKey: meKeys.all });
    await router.navigate({ to: '/', search: { shelf: 3 } });

    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ redirect: '/?shelf=3' });
    expect(queryClient.getQueryData(meKeys.detail())).toBeUndefined();
  });

  it('asks the API for /me only once when there was no Session to begin with', async () => {
    let calls = 0;
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    server.events.on('request:start', () => {
      calls++;
    });
    const { router } = renderApp('/');

    await screen.findByRole('link', { name: 'Se connecter avec Google' });
    expect(router.state.location.pathname).toBe('/login');
    expect(calls).toBe(1);
    server.events.removeAllListeners();
  });
});

// These wait out the query's one retry: the default 5 s is too tight.
vi.setConfig({ testTimeout: 20_000 });

async function idleOnHome() {
  server.use(meHandler(aMe({ language: 'en' })));
  const app = renderApp('/', { languages: ['en'] });
  expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();
  await act(() => vi.advanceTimersByTimeAsync(10 * 60_000));
  return app;
}

describe('a Session left idle for a while', () => {
  // Installed before the app renders, so the cache's own timers are faked too.
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('keeps showing pages when the API then goes down', async () => {
    const { router } = await idleOnHome();

    server.use(meHandler(aProblem(503, 'unavailable')));
    await act(() => router.navigate({ to: '/group' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'The group' }, { timeout: 5000 })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Can’t reach Hexbound' })).not.toBeInTheDocument();
  });

  it('still sends the User to /login when a request then gets a 401', async () => {
    const { router } = await idleOnHome();

    server.use(meHandler(aProblem(401, 'unauthenticated')));
    await act(() => expect(unwrap(getMe())).rejects.toThrow());

    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ redirect: '/' });
  });
});
