import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getGetMeUrl, getLogoutUrl, type Me } from '@shelf/contract';
import { meKeys, NNBSP } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

/** The API with a Session that `POST /auth/logout` revokes. */
function apiWithSession(user: Me = aMe(), logout: () => Response = () => new HttpResponse(null, { status: 204 })) {
  const state = { signedIn: true, logoutCalls: 0 };
  const signedOut = problemResponse(aProblem(401, 'unauthenticated'));
  const meUrl = apiUrl(getGetMeUrl());
  const logoutUrl = apiUrl(getLogoutUrl());
  server.use(
    http.get(meUrl, () => (state.signedIn ? HttpResponse.json(user) : signedOut.clone())),
    http.post(logoutUrl, () => {
      state.logoutCalls++;
      const response = logout();
      // Revoked now, or already gone (401).
      if (response.ok || response.status === 401) state.signedIn = false;
      return response;
    }),
  );
  return state;
}

describe('the signed-in frame', () => {
  it('shows the app name and the User’s display name', async () => {
    apiWithSession(aMe({ language: 'en', display_name: 'Ada' }));
    renderApp('/', { languages: ['en'] });

    const header = await screen.findByRole('banner');
    expect(within(header).getByRole('link', { name: 'Hexbound' })).toHaveAttribute('href', '/');
    expect(within(header).getByRole('navigation', { name: 'Navigation' })).toBeInTheDocument();
    expect(within(header).getByRole('button', { name: 'Menu: Ada' })).toHaveTextContent('Ada');
  });

  it('lets the keyboard skip to the page, without a new history entry', async () => {
    apiWithSession(aMe({ language: 'en' }));
    const { user, router } = renderApp('/', { languages: ['en'] });

    const skip = await screen.findByRole('link', { name: 'Skip to content' });
    await user.tab();
    expect(skip).toHaveFocus();
    await user.keyboard('{Enter}');

    expect(screen.getByRole('main')).toHaveFocus();
    expect(router.history).toHaveLength(1);
  });

  it('opens the user menu from the keyboard', async () => {
    apiWithSession();
    const { user } = renderApp('/');

    await screen.findByRole('button', { name: `Menu${NNBSP}: Ada` });
    // The skip link, the app name, the five places, “Add”, then the user menu.
    for (let stop = 0; stop < 9; stop++) await user.tab();
    expect(screen.getByRole('button', { name: `Menu${NNBSP}: Ada` })).toHaveFocus();
    await user.keyboard('{Enter}');

    expect(await screen.findByRole('menuitem', { name: 'Se déconnecter' })).toBeInTheDocument();
  });

  it('shows the new name once the User is refreshed (after PATCH /me, say)', async () => {
    apiWithSession(aMe({ language: 'en', display_name: 'Ada' }));
    const { router, queryClient } = renderApp('/', { languages: ['en'] });
    await screen.findByRole('button', { name: 'Menu: Ada' });

    server.use(meHandler(aMe({ language: 'en', display_name: 'Countess' })));
    await queryClient.invalidateQueries({ queryKey: meKeys.all });
    await router.navigate({ to: '/', search: { x: 1 } });

    expect(await screen.findByRole('button', { name: 'Menu: Countess' })).toBeInTheDocument();
  });
});

describe('signing out', () => {
  it('revokes the Session, forgets cached data and lands on /login', async () => {
    const api = apiWithSession(aMe({ language: 'en' }));
    const { router, queryClient, user } = renderApp('/', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada' }));
    // A signed-in page marks the browser, so that `/` serves it the app and not the blog.
    expect(document.cookie).toContain('shelf_member=1');
    await user.click(await screen.findByRole('menuitem', { name: 'Sign out' }));

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    expect(document.cookie).not.toContain('shelf_member');
    expect(api.logoutCalls).toBe(1);
    expect(router.state.location.pathname).toBe('/login');
    expect(router.state.location.search).toEqual({});
    expect(queryClient.getQueryData(meKeys.detail())).toBeUndefined();
  });

  it('lands on /login when the Session had already ended', async () => {
    apiWithSession(aMe({ language: 'en' }), () => problemResponse(aProblem(401, 'unauthenticated')));
    const { router, user } = renderApp('/', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Sign out' }));

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.search).toEqual({});
    });
  });

  it('says so and stays signed in when the API could not sign the User out', async () => {
    apiWithSession(aMe({ language: 'en' }), () => problemResponse(aProblem(500, 'internal')));
    const { router, user } = renderApp('/', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Sign out' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('Signing out failed. Try again.');
    expect(router.state.location.pathname).toBe('/');
  });
});
