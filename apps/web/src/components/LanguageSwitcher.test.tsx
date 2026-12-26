import { act, screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import { getGetMeUrl, getLogoutUrl, getUpdateMeUrl, type Me, type UpdateMe } from '@shelf/contract';
import { NNBSP } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const signedOut = () => meHandler(aProblem(401, 'unauthenticated'));

/** The API for a signed-in User: `PATCH /me` stores what it is sent, unless `answer` answers instead. */
function apiWithUser(user: Me, answer: (patch: UpdateMe) => Response | undefined | Promise<Response | undefined> = () => undefined) {
  const state = { user, patches: [] as UpdateMe[] };
  const updateMe = async ({ request }: { request: Request }) => {
    const patch = (await request.json()) as UpdateMe;
    state.patches.push(patch);
    const answered = await answer(patch);
    if (answered) return answered;
    state.user = { ...state.user, ...patch };
    return HttpResponse.json(state.user);
  };
  const meUrl = apiUrl(getGetMeUrl());
  const updateMeUrl = apiUrl(getUpdateMeUrl());
  const logoutUrl = apiUrl(getLogoutUrl());
  server.use(
    http.get(meUrl, () => HttpResponse.json(state.user)),
    http.patch(updateMeUrl, updateMe),
    http.post(logoutUrl, () => new HttpResponse(null, { status: 204 })),
  );
  return state;
}

async function pick(user: ReturnType<typeof renderApp>['user'], from: { name: string }, to: string) {
  await user.click(await screen.findByRole('button', from));
  await user.click(await screen.findByRole('menuitemradio', { name: to }));
}

const inFrench = { name: `FR (Langue${NNBSP}: Français)` };
const inEnglish = { name: 'EN (Language: English)' };

describe('the language switcher', () => {
  it('on /login, switches every visible string to the chosen language', async () => {
    server.use(signedOut());
    const { user } = renderApp('/login', { languages: ['fr-FR', 'fr'] });
    // Domain terms come from the shared `domain` namespace, lower-cased inside a sentence.
    expect(await screen.findByText('On se connecte, et on retrouve sa bibliothèque.')).toBeInTheDocument();

    await user.click(await screen.findByRole('button', { name: `FR (Langue${NNBSP}: Français)` }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'English' }));

    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
    expect(screen.getByText('Sign in to get to your library.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute('lang', 'en');
  });

  it('in the signed-in frame, works from the keyboard and switches the shared domain and error strings too', async () => {
    apiWithUser(aMe());
    const { user, i18n } = renderApp('/', { languages: ['fr-FR', 'fr'] });
    const header = await screen.findByRole('banner');
    await screen.findByRole('heading', { name: 'Accueil' });

    within(header)
      .getByRole('button', { name: `FR (Langue${NNBSP}: Français)` })
      .focus();
    await user.keyboard('{Enter}');
    await screen.findByRole('menuitemradio', { name: 'Français', checked: true });
    await user.keyboard('{ArrowDown}{Enter}');

    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
    expect(within(header).getByRole('button', { name: 'Menu: Ada' })).toBeInTheDocument();
    expect(within(header).getByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    // No screen shows them yet; they live in the same i18n instance, under @shelf/shared's namespaces.
    expect(i18n.t('domain:library')).toBe('Library');
    expect(i18n.t('errors:network')).toBe('Can’t reach the server. Check your connection and try again.');
  });

  it('with nothing saved, shows the browser’s language, French for any other', async () => {
    server.use(signedOut());
    const english = renderApp('/login', { languages: ['en-GB', 'en'] });
    expect(await screen.findByRole('button', { name: 'EN (Language: English)' })).toBeInTheDocument();
    english.unmount();

    renderApp('/login', { languages: ['de-DE', 'de'] });
    expect(await screen.findByRole('button', { name: `FR (Langue${NNBSP}: Français)` })).toBeInTheDocument();
  });

  it('keeps the choice across reloads, over the browser’s language', async () => {
    server.use(signedOut());
    const first = renderApp('/login', { languages: ['en-US', 'en'] });
    await first.user.click(await screen.findByRole('button', { name: 'EN (Language: English)' }));
    await first.user.click(await screen.findByRole('menuitemradio', { name: 'Français' }));
    await screen.findByRole('link', { name: 'Se connecter avec Google' });
    first.unmount();

    renderApp('/login', { languages: ['en-US', 'en'] });

    expect(await screen.findByRole('link', { name: 'Se connecter avec Google' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: `FR (Langue${NNBSP}: Français)` })).toBeInTheDocument();
  });
});

describe('the User’s language', () => {
  it('is shown once signed in, over the browser’s and an earlier choice, and stays after signing out', async () => {
    server.use(signedOut());
    const before = renderApp('/login', { languages: ['fr'] });
    await pick(before.user, inFrench, 'English');
    await screen.findByRole('button', inEnglish);
    before.unmount();

    const api = apiWithUser(aMe({ language: 'fr' }));
    const { user } = renderApp('/', { languages: ['en'] });
    expect(await screen.findByRole('heading', { name: 'Accueil' })).toBeInTheDocument();
    expect(api.patches).toEqual([]);

    server.use(signedOut());
    await user.click(screen.getByRole('button', { name: `Menu${NNBSP}: Ada` }));
    await user.click(await screen.findByRole('menuitem', { name: 'Se déconnecter' }));
    expect(await screen.findByRole('link', { name: 'Se connecter avec Google' })).toBeInTheDocument();
    expect(screen.getByRole('button', inFrench)).toBeInTheDocument();
  });

  it('is saved when switched, and survives navigating and a reload', async () => {
    const api = apiWithUser(aMe({ role: 'admin' }));
    const first = renderApp('/', { languages: ['fr'] });
    await pick(first.user, inFrench, 'English');
    await screen.findByRole('heading', { name: 'Home' });
    await waitFor(() => {
      expect(api.patches).toEqual([{ language: 'en' }]);
    });
    await act(() => first.router.navigate({ to: '/admin' }));
    expect(screen.getByRole('button', inEnglish)).toBeInTheDocument();
    first.unmount();
    localStorage.clear();

    renderApp('/', { languages: ['fr'] });
    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
  });

  it('switched on another device is shown at the next load', async () => {
    const api = apiWithUser(aMe());
    const first = renderApp('/', { languages: ['fr'] });
    await screen.findByRole('heading', { name: 'Accueil' });
    first.unmount();

    api.user = aMe({ language: 'en' });
    renderApp('/', { languages: ['fr'] });
    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
  });

  it('goes back, with an error in it, when it cannot be saved', async () => {
    let isFailing = true;
    const api = apiWithUser(aMe(), () => (isFailing ? problemResponse(aProblem(500, 'internal')) : undefined));
    const { user } = renderApp('/', { languages: ['fr'] });
    await pick(user, inFrench, 'English');

    expect(await screen.findByRole('alert')).toHaveTextContent('La langue n’a pas été enregistrée. Réessaie.');
    expect(screen.getByRole('heading', { name: 'Accueil' })).toBeInTheDocument();

    isFailing = false;
    await pick(user, inFrench, 'English');
    expect(await screen.findByRole('heading', { name: 'Home' })).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await waitFor(() => {
      expect(api.user.language).toBe('en');
    });
  });

  it('ends on the last of several quick switches, on screen and on the server', async () => {
    let isReleased = false;
    const released = () =>
      vi.waitFor(
        () => {
          expect(isReleased).toBe(true);
        },
        { timeout: 4000 },
      );
    const api = apiWithUser(aMe(), async () => {
      await released();
      return undefined;
    });
    const { user } = renderApp('/', { languages: ['fr'] });
    await pick(user, inFrench, 'English');
    await pick(user, inEnglish, 'Français');
    isReleased = true;

    await waitFor(() => {
      expect(api.patches).toEqual([{ language: 'en' }, { language: 'fr' }]);
    });
    expect(api.user.language).toBe('fr');
    expect(screen.getByRole('button', inFrench)).toBeInTheDocument();
  });

  it('sends the User to /login when the Session has ended, with no error about the language', async () => {
    apiWithUser(aMe(), () => problemResponse(aProblem(401, 'unauthenticated')));
    const { user, router } = renderApp('/', { languages: ['fr'] });
    await screen.findByRole('heading', { name: 'Accueil' });
    server.use(signedOut());
    await pick(user, inFrench, 'English');

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login');
    });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('is not sent when picked on /login', async () => {
    server.use(signedOut());
    // A PATCH has no handler here, so sending one would fail the test.
    const { user } = renderApp('/login', { languages: ['fr'] });
    await pick(user, inFrench, 'English');
    expect(await screen.findByRole('link', { name: 'Sign in with Google' })).toBeInTheDocument();
  });
});
