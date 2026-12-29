import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import { getGetMeUrl, getLogoutUrl, getUpdateMeUrl, type Me, type Problem, type UpdateMe } from '@shelf/contract';
import { NNBSP } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const newcomer = () => aMe({ display_name: null, google_name: 'Ada Lovelace' });

/**
 * The API for a signed-in User: `PATCH /me` stores what it is sent (or answers `refuse` if given), and
 * `GET /me` returns the User as stored.
 */
function apiWithUser(user: Me, refuse?: () => Problem) {
  const state = { user, patches: [] as UpdateMe[] };
  const updateMe = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as UpdateMe;
    state.patches.push(body);
    if (refuse) return problemResponse(refuse());
    state.user = { ...state.user, ...body };
    return HttpResponse.json(state.user);
  };
  const meUrl = apiUrl(getGetMeUrl());
  const updateMeUrl = apiUrl(getUpdateMeUrl());
  server.use(
    http.get(meUrl, () => HttpResponse.json(state.user)),
    http.patch(updateMeUrl, updateMe),
  );
  return state;
}

/** A control character (BEL), which the shared rule refuses. */
const bell = String.fromCodePoint(7);

const nameField = () => screen.findByRole('textbox', { name: 'Display name' });
const saveButton = () => screen.getByRole('button', { name: 'Continue' });

describe('a User without a display name', () => {
  it.each(['/', '/?shelf=2', '/admin'])('is sent from %s to the step, outside the frame', async (path) => {
    apiWithUser(newcomer());
    const { router } = renderApp(path, { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Choose your display name' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/display-name');
    expect(screen.queryByRole('navigation')).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Add' })).not.toBeInTheDocument();
  });

  it('finds the field filled in with their Google name', async () => {
    apiWithUser(newcomer());
    renderApp('/', { languages: ['en'] });

    expect(await nameField()).toHaveValue('Ada Lovelace');
  });

  it('can switch the language there, its first screen', async () => {
    apiWithUser(newcomer());
    const { user } = renderApp('/', { languages: ['fr-FR', 'fr'] });

    await user.click(await screen.findByRole('button', { name: `FR (Langue${NNBSP}: Français)` }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'English' }));

    expect(await screen.findByRole('heading', { name: 'Choose your display name' })).toBeInTheDocument();
    expect(await nameField()).toHaveValue('Ada Lovelace');
  });

  it('finds the field empty when Google gave no name', async () => {
    apiWithUser(aMe({ language: 'en', display_name: null, google_name: null }));
    renderApp('/', { languages: ['en'] });

    expect(await nameField()).toHaveValue('');
  });
});

const signsOut = (answer: () => Response) => http.post(apiUrl(getLogoutUrl()), answer);
/** A sign-out the API accepts, after which `GET /me` knows nobody. */
function signedOutAnswer() {
  const nobody = aProblem(401, 'unauthenticated');
  server.use(meHandler(nobody));
  return new HttpResponse(null, { status: 204 });
}
const failedAnswer = () => problemResponse(aProblem(500, 'internal'));

describe('the account menu on the step', () => {
  it('says who is signed in and only offers to sign out', async () => {
    apiWithUser(newcomer());
    server.use(signsOut(signedOutAnswer));
    const { router, user } = renderApp('/', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada Lovelace' }));

    const menu = await screen.findByRole('menu');
    expect(menu).toHaveTextContent('Ada Lovelace');
    expect(menu).toHaveTextContent('ada@example.com');
    expect(within(menu).getAllByRole('menuitem')).toHaveLength(1);

    await user.click(within(menu).getByRole('menuitem', { name: 'Sign out' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login');
    });
  });

  it('says when signing out failed', async () => {
    apiWithUser(newcomer());
    server.use(signsOut(failedAnswer));
    const { router, user } = renderApp('/', { languages: ['en'] });

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada Lovelace' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Sign out' }));

    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/display-name');
  });
});

describe('a name the shared rules refuse', () => {
  it.each([
    ['empty', ' '.repeat(3), 'Enter a display name.'],
    ['too long', 'a'.repeat(41), 'The display name must be 40 characters or fewer.'],
    ['with control characters', `Ada${bell}`, 'The display name contains characters that are not allowed.'],
  ])('is refused when %s, before any request', async (_case, input, message) => {
    const api = apiWithUser(newcomer());
    const { user } = renderApp('/', { languages: ['en'] });

    const field = await nameField();
    await user.clear(field);
    field.focus();
    await user.paste(input);
    await user.click(saveButton());

    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(field).toHaveAttribute('aria-invalid', 'true');
    expect(api.patches).toEqual([]);
  });

  it('is explained in French too', async () => {
    apiWithUser(newcomer());
    const { user } = renderApp('/');

    await user.clear(await screen.findByRole('textbox', { name: 'Nom d’affichage' }));
    await user.click(screen.getByRole('button', { name: 'Continuer' }));

    expect(await screen.findByText('Entre un nom d’affichage.')).toBeInTheDocument();
  });
});

describe('a name another User has', () => {
  it('is reported as taken, keeping what the User typed', async () => {
    const api = apiWithUser(newcomer(), () => aProblem(409, 'conflict'));
    const { router, user } = renderApp('/', { languages: ['en'] });

    const field = await nameField();
    await user.clear(field);
    await user.type(field, 'Ada');
    await user.click(saveButton());

    expect(await screen.findByText('This display name is already taken.')).toBeInTheDocument();
    expect(field).toHaveValue('Ada');
    expect(api.patches).toEqual([{ display_name: 'Ada', language: 'en' }]);
    expect(router.state.location.pathname).toBe('/display-name');
  });

  it('is reported in French too', async () => {
    apiWithUser(newcomer(), () => aProblem(409, 'conflict'));
    const { user } = renderApp('/');

    await screen.findByRole('textbox', { name: 'Nom d’affichage' });
    await user.click(screen.getByRole('button', { name: 'Continuer' }));

    expect(await screen.findByText('Ce nom est déjà pris.')).toBeInTheDocument();
  });
});

describe('any other failure to save', () => {
  it('says what went wrong and stays on the step', async () => {
    apiWithUser(newcomer(), () => aProblem(500, 'internal'));
    const { router, user } = renderApp('/', { languages: ['en'] });

    await nameField();
    await user.click(saveButton());

    expect(await screen.findByRole('alert')).toHaveTextContent('Something went wrong on the server. Please try again later.');
    expect(router.state.location.pathname).toBe('/display-name');
  });
});

describe('saving the name', () => {
  it('sends the trimmed name with the language on screen, refreshes the User and goes home', async () => {
    const api = apiWithUser(newcomer());
    const { router, user } = renderApp('/', { languages: ['en'] });

    const field = await nameField();
    await user.clear(field);
    await user.type(field, '  Countess  ');
    await user.click(saveButton());

    // The frame shows the name `GET /me` now returns.
    expect(await screen.findByRole('button', { name: 'Menu: Countess' }, { timeout: 3000 })).toBeInTheDocument();
    expect(api.patches).toEqual([{ display_name: 'Countess', language: 'en' }]);
    expect(router.state.location.href).toBe('/');
  });

  it('keeps the language on screen, although Me says French until then', async () => {
    const api = apiWithUser(aMe({ display_name: null, language: 'fr' }));
    const { user } = renderApp('/', { languages: ['en'] });

    expect(await nameField()).toBeInTheDocument();
    await user.click(saveButton());

    expect(await screen.findByRole('heading', { name: 'Reading' }, { timeout: 3000 })).toBeInTheDocument();
    expect(api.patches).toEqual([{ display_name: 'Ada Lovelace', language: 'en' }]);
  });

  it('saves the language again when it was switched meanwhile', async () => {
    let isReleased = false;
    const released = () =>
      vi.waitFor(
        () => {
          expect(isReleased).toBe(true);
        },
        { timeout: 4000 },
      );
    const api = apiWithUser(newcomer());
    const slowly = async ({ request }: { request: Request }) => {
      const body = (await request.json()) as UpdateMe;
      api.patches.push(body);
      await released();
      api.user = { ...api.user, ...body };
      return HttpResponse.json(api.user);
    };
    const updateMeUrl = apiUrl(getUpdateMeUrl());
    server.use(http.patch(updateMeUrl, slowly, { once: true }));
    const { user } = renderApp('/', { languages: ['en'] });
    await nameField();
    await user.click(saveButton());
    await user.click(screen.getByRole('button', { name: 'EN (Language: English)' }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'Français' }));
    isReleased = true;

    expect(await screen.findByRole('heading', { name: 'En cours' }, { timeout: 3000 })).toBeInTheDocument();
    expect(api.patches).toEqual([{ display_name: 'Ada Lovelace', language: 'en' }, { language: 'fr' }]);
  });

  it('continues to the page the User opened', async () => {
    apiWithUser(newcomer());
    const { router, user } = renderApp('/?shelf=2', { languages: ['en'] });

    await nameField();
    await user.click(saveButton());

    expect(await screen.findByRole('heading', { name: 'Reading' }, { timeout: 3000 })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.href).toBe('/?shelf=2');
    });
  });

  it('continues to the page the User wanted before signing in with Google', async () => {
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    const first = renderApp('/?shelf=2', { languages: ['en'] });
    await screen.findByRole('link', { name: 'Continue with Google' });
    first.unmount();

    // Google signs the User in and the API sends them to `/`.
    apiWithUser(newcomer());
    const { router, user } = renderApp('/', { languages: ['en'] });
    await nameField();
    await user.click(saveButton());

    expect(await screen.findByRole('heading', { name: 'Reading' }, { timeout: 3000 })).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.href).toBe('/?shelf=2');
    });
  });
});

describe('a User who has a display name', () => {
  it('is sent home from the step', async () => {
    apiWithUser(aMe({ language: 'en', display_name: 'Ada' }));
    const { router } = renderApp('/display-name', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();
    expect(router.state.location.href).toBe('/');
  });

  it('never sees the step', async () => {
    apiWithUser(aMe({ language: 'en', display_name: 'Ada' }));
    const { router } = renderApp('/?shelf=2', { languages: ['en'] });

    expect(await screen.findByRole('heading', { name: 'Reading' })).toBeInTheDocument();
    expect(router.state.location.href).toBe('/?shelf=2');
  });
});
