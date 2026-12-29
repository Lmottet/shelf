import { screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getDeleteOwnDiscordLinkUrl, getGetOwnDiscordLinkUrl } from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const signedIn = () => meHandler(aMe({ language: 'en' }));
const en = { languages: ['en'] };
const howToLink = 'To link your Discord account, type /link on Discord.';

const readUrl = () => apiUrl(getGetOwnDiscordLinkUrl());
const linked = () => http.get(readUrl(), () => HttpResponse.json({ discord_name: 'Lea' }));
const unlinked = () => http.get(readUrl(), () => problemResponse(aProblem(404, 'not_found')));
const unlinks = (answer: () => Response = () => new HttpResponse(null, { status: 204 })) => http.delete(apiUrl(getDeleteOwnDiscordLinkUrl()), answer);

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
