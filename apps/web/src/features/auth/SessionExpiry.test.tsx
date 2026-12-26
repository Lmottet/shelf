import { screen, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { meKeys } from '@shelf/shared';

import { meQuery } from '@/lib/session';
import { aMe, aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

describe('a Session that expires while the User is signed in', () => {
  it('sends the User to /login on the next request, forgetting cached data and keeping the path', async () => {
    server.use(meHandler(aMe({ language: 'en' })));
    const { router, queryClient } = renderApp('/?shelf=2', { languages: ['en'] });
    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();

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
    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();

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
