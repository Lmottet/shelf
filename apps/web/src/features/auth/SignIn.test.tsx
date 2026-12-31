import { screen, waitFor } from '@testing-library/react';
import { delay, http } from 'msw';
import { describe, expect, it } from 'vitest';

import { getGetMeUrl } from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler } from '@/test/api';
import { itemsHandler } from '@/test/library';
import { memberPages, noDiscordLink } from '@/test/member-pages';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';
import { apiReturnPaths } from '@/utils/return-path';

const signedOut = () => meHandler(aProblem(401, 'unauthenticated'));
const googleStart = (redirect: string) => apiUrl(`/auth/google/start?redirect=${encodeURIComponent(redirect)}`);

describe('without a Session', () => {
  it('a signed-in page sends the visitor to /login, keeping the path they wanted', async () => {
    server.use(signedOut());
    const { router } = renderApp('/?shelf=2', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/login');
    expect(router.state.location.search).toEqual({ redirect: '/?shelf=2' });
  });

  it('pressing “Sign in” marks this browser as a member’s', async () => {
    server.use(signedOut());
    const { user } = renderApp('/login', { languages: ['en'] });
    const link = await screen.findByRole('link', { name: 'Continue with Google' });
    // jsdom cannot leave the page: keep it here.
    link.addEventListener('click', (event) => {
      event.preventDefault();
    });
    document.cookie = 'shelf_member=; Path=/; Max-Age=0';

    await user.click(link);

    expect(document.cookie).toContain('shelf_member=1');
  });

  it('a middle-click on the button marks the browser too', async () => {
    server.use(signedOut());
    const { user } = renderApp('/login', { languages: ['en'] });
    const link = await screen.findByRole('link', { name: 'Continue with Google' });
    // jsdom cannot leave the page: keep it here.
    link.addEventListener('auxclick', (event) => {
      event.preventDefault();
    });
    document.cookie = 'shelf_member=; Path=/; Max-Age=0';

    await user.pointer({ keys: '[MouseMiddle]', target: link });

    expect(document.cookie).toContain('shelf_member=1');
  });

  it('after Google, the User lands on the path they wanted, even one the API does not return to', async () => {
    server.use(signedOut());
    const first = renderApp('/?shelf=2', { languages: ['en'] });
    // The API only returns to a few exact paths, so the button asks for home.
    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toHaveAttribute('href', googleStart('/'));
    first.unmount();

    // Google signs the User in and the API sends them to `/` in the same tab.
    server.use(meHandler(aMe({ language: 'en' })));
    const { router } = renderApp('/', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.href).toBe('/?shelf=2');
    });
  });

  it.each([...memberPages, { path: '/profile', en: 'Profile' }])('after Google, the User is back on $path', async ({ path, en }) => {
    server.use(signedOut());
    const first = renderApp(path, { languages: ['en'] });
    await screen.findByRole('link', { name: 'Continue with Google' });
    expect(first.router.state.location.search).toEqual({ redirect: path });
    first.unmount();

    // The API may have returned to `/`, detail addresses not being in its list: the tab remembers.
    server.use(meHandler(aMe({ language: 'en' })), noDiscordLink(), itemsHandler());
    const { router } = renderApp('/', { languages: ['en'] });

    expect(await screen.findByRole('heading', { level: 1, name: en })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.href).toBe(path);
    });
  });

  it('goes back to the original path only once', async () => {
    server.use(signedOut());
    const first = renderApp('/?shelf=2');
    await screen.findByRole('link', { name: 'Continuer avec Google' });
    first.unmount();
    server.use(meHandler(aMe()));
    const second = renderApp('/');
    await waitFor(() => {
      expect(second.router.state.location.href).toBe('/?shelf=2');
    });
    second.unmount();

    const { router } = renderApp('/');

    expect(await screen.findByRole('heading', { name: 'En cours' })).toBeInTheDocument();
    expect(router.state.location.href).toBe('/');
  });

  it('shows a loading state while a cold API wakes up', async () => {
    const meUrl = apiUrl(getGetMeUrl());
    server.use(http.get(meUrl, () => delay('infinite')));
    renderApp('/', { languages: ['en'] });

    expect(await screen.findByRole('status', {}, { timeout: 3000 })).toHaveTextContent('Loading…');
  });
});

describe('/login', () => {
  it('links the Google button to the API, asking to come back to an allowed path', async () => {
    server.use(signedOut());
    renderApp('/login?redirect=/admin', { languages: ['en'] });

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toHaveAttribute('href', googleStart('/admin'));
  });

  // The API's list: the places a sign-in can return to even if the tab forgot.
  it.each([...apiReturnPaths])('%s is an address that exists, which the Google button asks for', async (path) => {
    server.use(signedOut());
    const first = renderApp(`/login?redirect=${path}`, { languages: ['en'] });
    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toHaveAttribute('href', googleStart(path));
    first.unmount();

    server.use(meHandler(aMe({ language: 'en', role: 'admin' })), noDiscordLink());
    renderApp(path, { languages: ['en'] });

    expect(await screen.findByRole('heading', { level: 1 })).not.toHaveTextContent('Page not found');
  });

  it('asks to come back home when there is no path to return to', async () => {
    server.use(signedOut());
    renderApp('/login');

    expect(await screen.findByRole('link', { name: 'Continuer avec Google' })).toHaveAttribute('href', googleStart('/'));
  });

  it.each(['//evil.example/', String.raw`/\evil.example/`, '/%09/evil.example', '/%0A/evil.example', 'https://evil.example/'])(
    'ignores a return path on another origin (%s)',
    async (redirect) => {
      server.use(signedOut());
      const first = renderApp(`/login?redirect=${redirect}`);
      await screen.findByRole('link', { name: 'Continuer avec Google' });
      first.unmount();
      server.use(meHandler(aMe()));

      const { router } = renderApp('/');

      expect(await screen.findByRole('heading', { name: 'En cours' })).toBeInTheDocument();
      expect(router.state.location.href).toBe('/');
    },
  );

  it('forgets a return path from an abandoned sign-in when opened on its own', async () => {
    server.use(signedOut());
    const abandoned = renderApp('/login?redirect=/?shelf=2');
    await screen.findByRole('link', { name: 'Continuer avec Google' });
    abandoned.unmount();
    const plain = renderApp('/login');
    await screen.findByRole('link', { name: 'Continuer avec Google' });
    plain.unmount();
    server.use(meHandler(aMe()));

    const { router } = renderApp('/');

    expect(await screen.findByRole('heading', { name: 'En cours' })).toBeInTheDocument();
    expect(router.state.location.href).toBe('/');
  });

  it('keeps the return path when the API sends the User back after a failed sign-in', async () => {
    server.use(signedOut());
    const first = renderApp('/login?redirect=/?shelf=2');
    await screen.findByRole('link', { name: 'Continuer avec Google' });
    first.unmount();
    // Google was unreachable: the API answers /login?error=unavailable, with no `redirect`.
    const failed = renderApp('/login?error=unavailable');
    await screen.findByRole('alert');
    failed.unmount();
    server.use(meHandler(aMe()));

    const { router } = renderApp('/');

    await waitFor(() => {
      expect(router.state.location.href).toBe('/?shelf=2');
    });
  });

  it('shows one neutral message when sign-in was refused', async () => {
    server.use(signedOut());
    renderApp('/login?error=1', { languages: ['en'] });

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'That didn’t work. Hexbound is by invitation: use the Google account that was invited, or ask the person who invited you.',
    );
  });

  it('says the account is disabled when it is', async () => {
    server.use(signedOut());
    renderApp('/login?error=disabled', { languages: ['en'] });

    expect(await screen.findByRole('alert')).toHaveTextContent('This account is disabled. An admin can enable it again.');
  });

  it('says Google is unavailable when it could not be reached', async () => {
    server.use(signedOut());
    renderApp('/login?error=unavailable');

    expect(await screen.findByRole('alert')).toHaveTextContent('Google ne répond pas pour le moment. Mieux vaut réessayer dans un instant.');
  });

  it('shows no message otherwise', async () => {
    server.use(signedOut());
    renderApp('/login?error=whatever');

    await screen.findByRole('link', { name: 'Continuer avec Google' });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('sends a signed-in User home', async () => {
    server.use(meHandler(aMe({ language: 'en' })));
    const { router } = renderApp('/login', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});
