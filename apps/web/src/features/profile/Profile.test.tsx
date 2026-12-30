import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getDeleteOwnDiscordLinkUrl,
  getGetMeUrl,
  getGetOwnDiscordLinkUrl,
  getListSessionsUrl,
  getLogoutAllUrl,
  getLogoutUrl,
  getRevokeSessionUrl,
  getUpdateMeUrl,
  type Problem,
  type SessionInfo,
  type UpdateMe,
} from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

type User = ReturnType<typeof renderApp>['user'];

const signedIn = () => meHandler(aMe({ language: 'en' }));
const en = { languages: ['en'] };
const howToLink = 'To link your Discord account, type /link on Discord.';

const readUrl = () => apiUrl(getGetOwnDiscordLinkUrl());
const linked = () => http.get(readUrl(), () => HttpResponse.json({ discord_name: 'Lea' }));
const unlinked = () => http.get(readUrl(), () => problemResponse(aProblem(404, 'not_found')));
/** Unlinks, or says it is gone already: either way the next read finds no link. */
const unlinks = (answer: () => Response = () => new HttpResponse(null, { status: 204 })) =>
  http.delete(apiUrl(getDeleteOwnDiscordLinkUrl()), () => {
    const answered = answer();
    if (answered.status === 204 || answered.status === 404) server.use(unlinked());
    return answered;
  });

const discord = () => screen.findByRole('region', { name: 'Discord' });

describe('/profile', () => {
  it('is reached from the user menu', async () => {
    server.use(signedIn(), unlinked());
    const { router, user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Menu: Ada' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Profile' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Profile' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/profile');
  });

  it('links to the privacy page', async () => {
    server.use(signedIn(), unlinked());
    const { router, user } = renderApp('/profile', en);

    await user.click(await screen.findByRole('link', { name: 'Privacy' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Privacy' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/privacy');
  });

  it('says how to link when nothing is linked', async () => {
    server.use(signedIn(), unlinked());
    renderApp('/profile', en);

    expect(await within(await discord()).findByText(howToLink)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Unlink' })).not.toBeInTheDocument();
  });

  it('names the linked Discord account and unlinks it', async () => {
    server.use(signedIn(), linked(), unlinks());
    const { user } = renderApp('/profile', en);

    expect(await screen.findByText('Linked as Lea.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Unlink' }));

    expect(await screen.findByText(howToLink)).toBeInTheDocument();
  });

  it('shows a link already removed elsewhere as unlinked', async () => {
    server.use(
      signedIn(),
      linked(),
      unlinks(() => problemResponse(aProblem(404, 'not_found'))),
    );
    const { user } = renderApp('/profile', en);

    await user.click(await screen.findByRole('button', { name: 'Unlink' }));

    expect(await screen.findByText(howToLink)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('keeps the link and says why when unlinking fails', async () => {
    server.use(
      signedIn(),
      linked(),
      unlinks(() => problemResponse(aProblem(500, 'internal'))),
    );
    const { user } = renderApp('/profile', en);

    await user.click(await screen.findByRole('button', { name: 'Unlink' }));

    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(screen.getByText('Linked as Lea.')).toBeInTheDocument();
  });

  it('offers to try again when the link cannot be read', async () => {
    server.use(
      signedIn(),
      http.get(readUrl(), () => problemResponse(aProblem(403, 'forbidden'))),
    );
    const { user } = renderApp('/profile', en);
    const retry = await screen.findByRole('button', { name: 'Try again' });

    server.use(linked());
    await user.click(retry);

    expect(await screen.findByText('Linked as Lea.')).toBeInTheDocument();
  });
});

/** `PATCH /me` and `GET /me` over one stored User, or the Problem the change answers. */
function apiWithName(refuse?: Problem) {
  const state = { user: aMe({ language: 'en' }), patches: [] as UpdateMe[] };
  const me = () => HttpResponse.json(state.user);
  const rename = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as UpdateMe;
    state.patches.push(body);
    if (refuse) return problemResponse(refuse);
    state.user = { ...state.user, ...body };
    return HttpResponse.json(state.user);
  };
  const meUrl = apiUrl(getGetMeUrl());
  const updateUrl = apiUrl(getUpdateMeUrl());
  server.use(unlinked(), http.get(meUrl, me), http.patch(updateUrl, rename));
  return state;
}

const nameField = () => screen.findByRole('textbox', { name: 'Display name' });
const noContent = () => new HttpResponse(null, { status: 204 });
const failed = () => problemResponse(aProblem(500, 'internal'));
const gone = () => problemResponse(aProblem(404, 'not_found'));
const forbidden = () => problemResponse(aProblem(403, 'forbidden'));
/** The API knowing nobody any more. */
function endTheSession() {
  const nobody = aProblem(401, 'unauthenticated');
  server.use(meHandler(nobody));
  return noContent();
}

/** A sign-out at `path`, after which `GET /me` answers 401, as the API does. */
function signsOut(path: string = getLogoutUrl()) {
  const url = apiUrl(path);
  return http.post(url, endTheSession);
}

async function typeName(user: User, name: string) {
  const field = await nameField();
  await user.clear(field);
  await user.type(field, name);
  await user.click(screen.getByRole('button', { name: 'Save' }));
  return field;
}

describe('the display name on the Profile', () => {
  it('is shown with the account it belongs to', async () => {
    apiWithName();
    renderApp('/profile', en);

    expect(await nameField()).toHaveValue('Ada');
    expect(screen.getByRole('main')).toHaveTextContent('ada@example.com');
  });

  it('is changed with the button, alone, and the header follows', async () => {
    const api = apiWithName();
    const { user } = renderApp('/profile', en);

    const field = await typeName(user, '  Countess ');

    expect(await screen.findByRole('button', { name: 'Menu: Countess' })).toBeInTheDocument();
    await waitFor(() => {
      expect(field).toHaveValue('Countess');
    });
    expect(api.patches).toEqual([{ display_name: 'Countess' }]);
  });

  it('says under the field that another member has it, keeping what was typed', async () => {
    const taken = aProblem(409, 'conflict');
    apiWithName(taken);
    const { user } = renderApp('/profile', en);

    const field = await typeName(user, 'Grace');

    expect(await screen.findByText('This display name is already taken.')).toBeInTheDocument();
    expect(field).toHaveValue('Grace');
    expect(field).toHaveAttribute('aria-invalid', 'true');
  });

  it('says by the button that the save failed', async () => {
    const broken = aProblem(500, 'internal');
    apiWithName(broken);
    const { user } = renderApp('/profile', en);

    await typeName(user, 'Grace');

    expect(await screen.findByRole('alert')).toBeInTheDocument();
  });

  it('asks before the page is left with a change not saved', async () => {
    apiWithName();
    const { router, user } = renderApp('/profile', en);

    await user.type(await nameField(), ' L');
    await user.click(screen.getByRole('link', { name: 'Privacy' }));

    expect(await screen.findByRole('alertdialog')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/profile');
  });

  it('does not ask when signing out', async () => {
    apiWithName();
    server.use(signsOut());
    const { router, user } = renderApp('/profile', en);

    await user.type(await nameField(), ' L');
    await user.click(screen.getByRole('button', { name: 'Menu: Ada' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Sign out' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/login');
    });
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });
});

function aSession(overrides: Partial<SessionInfo> = {}): SessionInfo {
  return {
    id: '01936f7e-0000-7000-8000-0000000000a1',
    kind: 'web',
    current: false,
    created_at: '2026-11-02T10:00:00Z',
    last_used_at: '2026-12-01T10:00:00Z',
    ...overrides,
  };
}

const here = aSession({ current: true });
const phone = aSession({ id: '01936f7e-0000-7000-8000-0000000000a2', kind: 'mobile', last_used_at: '2026-12-20T10:00:00Z' });
const oldBrowser = aSession({ id: '01936f7e-0000-7000-8000-0000000000a3', last_used_at: '2026-11-05T10:00:00Z' });

const listUrl = () => apiUrl(getListSessionsUrl());
const lists = (...sessions: SessionInfo[]) => http.get(listUrl(), () => HttpResponse.json(sessions));
const revokes = (answer: () => Response) => {
  const url = apiUrl(getRevokeSessionUrl(phone.id));
  // Signed out, or gone already: either way the list no longer has it.
  return http.delete(url, () => {
    const answered = answer();
    if (answered.status === 204 || answered.status === 404) server.use(lists(here));
    return answered;
  });
};
const devices = () => screen.findByRole('region', { name: 'Sessions' });
async function rows() {
  const region = await devices();
  return within(region).findAllByRole('listitem');
}
/** The sign-out of the row at this place, once the list is read. */
async function signOutOfRow(at: number) {
  const found = await rows();
  const row = found.at(at);
  if (row === undefined) throw new Error(`no row ${String(at)}`);
  return { row, button: within(row).getByRole('button', { name: 'Sign out' }) };
}
async function signOutEverywhere() {
  const region = await devices();
  return within(region).getByRole('button', { name: 'Sign out everywhere' });
}

describe('the Sessions', () => {
  it('lists this one first, then the most recently used', async () => {
    server.use(signedIn(), unlinked(), lists(oldBrowser, phone, here));
    renderApp('/profile', en);

    const [first, second, third] = await rows();
    expect(first).toHaveTextContent('Web · this one');
    expect(second).toHaveTextContent('Phone');
    expect(second).toHaveTextContent('Last used December 20, 2026');
    expect(second).toHaveTextContent('Signed in since November 2, 2026');
    expect(third).toHaveTextContent('Last used November 5, 2026');
  });

  it.each([
    ['signed out', noContent],
    ['already gone', gone],
  ])('drops another one that is %s', async (_case, answer) => {
    server.use(signedIn(), unlinked(), lists(here, phone), revokes(answer));
    const { user } = renderApp('/profile', en);

    const { button } = await signOutOfRow(1);
    await user.click(button);

    await waitFor(async () => {
      expect(await rows()).toHaveLength(1);
    });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('keeps one that could not be signed out, and says why', async () => {
    server.use(signedIn(), unlinked(), lists(here, phone), revokes(failed));
    const { user } = renderApp('/profile', en);

    const { row, button } = await signOutOfRow(1);
    await user.click(button);

    expect(await within(row).findByRole('alert')).toBeInTheDocument();
    expect(await rows()).toHaveLength(2);
  });

  it('signs out of this one without asking, and goes to sign-in', async () => {
    server.use(signedIn(), unlinked(), lists(here), signsOut());
    const { router, user } = renderApp('/profile', en);

    const { button } = await signOutOfRow(0);
    await user.click(button);

    await waitFor(() => {
      expect(router.state.location.href).toBe('/login');
    });
  });

  it('signs out of all of them without asking, and goes to sign-in', async () => {
    const path = getLogoutAllUrl();
    server.use(signedIn(), unlinked(), lists(here), signsOut(path));
    const { router, user } = renderApp('/profile', en);

    const button = await signOutEverywhere();
    await user.click(button);

    await waitFor(() => {
      expect(router.state.location.href).toBe('/login');
    });
  });

  it('offers to try again when they cannot be read, the rest of the page working', async () => {
    const url = listUrl();
    server.use(signedIn(), unlinked(), http.get(url, forbidden));
    const { user } = renderApp('/profile', en);
    const region = await devices();
    const retry = await within(region).findByRole('button', { name: 'Try again' });
    expect(await screen.findByText(howToLink)).toBeInTheDocument();

    server.use(lists(here));
    await user.click(retry);

    expect(await rows()).toHaveLength(1);
  });
});
