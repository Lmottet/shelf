import { screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCancelDiscordLinkUrl,
  getConfirmDiscordLinkUrl,
  getDeleteOwnDiscordLinkUrl,
  getGetOwnDiscordLinkUrl,
  getPreviewDiscordLinkUrl,
  type LinkRequestPreview,
} from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const signedIn = (overrides = {}) => meHandler(aMe({ language: 'en', ...overrides }));
const signedOut = () => meHandler(aProblem(401, 'unauthenticated'));
const en = { languages: ['en'] };

/** The preview answers; returns the bodies it was sent. */
function previews(answer: Partial<LinkRequestPreview> = {}) {
  const sent: unknown[] = [];
  const url = apiUrl(getPreviewDiscordLinkUrl());
  server.use(
    http.post(url, async ({ request }) => {
      sent.push(await request.json());
      return HttpResponse.json({ discord_name: 'Lea', user_linked: false, discord_linked: false, ...answer });
    }),
  );
  return sent;
}

/** `url` answers 204; returns the bodies it was sent. */
function accepts(url: string) {
  const sent: unknown[] = [];
  server.use(
    http.post(apiUrl(url), async ({ request }) => {
      sent.push(await request.json());
      return new HttpResponse(null, { status: 204 });
    }),
  );
  return sent;
}

const gone = (url: string) => http.post(apiUrl(url), () => problemResponse(aProblem(404, 'not_found')));
const goneText = 'This address no longer works. To get a new one, type /link on Discord.';

describe('/link-discord', () => {
  it('names the Discord person, sends the token in the body only, and links on Confirm', async () => {
    server.use(signedIn());
    const previewed = previews();
    const confirmed = accepts(getConfirmDiscordLinkUrl());
    const { router, user } = renderApp('/link-discord#secret-token', en);

    expect(await screen.findByText(/^Lea, on Discord/)).toBeInTheDocument();
    expect(router.state.location.href).toBe('/link-discord');
    await user.click(screen.getByRole('button', { name: 'Confirm' }));

    expect(await screen.findByText('Linked. You can go back to Discord.')).toBeInTheDocument();
    expect(previewed).toEqual([{ token: 'secret-token' }]);
    expect(confirmed).toEqual([{ token: 'secret-token' }]);
    expect(sessionStorage).toHaveLength(0);
  });

  it('cancels the request', async () => {
    server.use(signedIn());
    previews();
    const cancelled = accepts(getCancelDiscordLinkUrl());
    const { user } = renderApp('/link-discord#secret-token', en);

    await user.click(await screen.findByRole('button', { name: 'Cancel' }));

    expect(await screen.findByText('Request cancelled. Nothing was linked.')).toBeInTheDocument();
    expect(cancelled).toEqual([{ token: 'secret-token' }]);
    expect(sessionStorage).toHaveLength(0);
  });

  it.each([
    [{ user_linked: true }, 'You have already linked a Discord account.'],
    [{ discord_linked: true }, 'This Discord account is already linked to someone.'],
  ])('says at once that a side is already linked (%o)', async (flags, message) => {
    server.use(signedIn());
    previews(flags);
    renderApp('/link-discord#secret-token', en);

    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    expect(screen.getByText(/^Lea, on Discord/)).toBeInTheDocument();
    expect(screen.queryByText(/^Confirm only if/)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Confirm' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Go to my profile' })).toHaveAttribute('href', '/profile');
  });

  it('offers Confirm again after unlinking on the profile and coming back', async () => {
    const readUrl = apiUrl(getGetOwnDiscordLinkUrl());
    const unlinkUrl = apiUrl(getDeleteOwnDiscordLinkUrl());
    server.use(
      signedIn(),
      http.get(readUrl, () => HttpResponse.json({ discord_name: 'Old' })),
      http.delete(unlinkUrl, () => {
        server.use(http.get(readUrl, () => problemResponse(aProblem(404, 'not_found'))));
        return new HttpResponse(null, { status: 204 });
      }),
    );
    previews({ user_linked: true });
    const { router, user } = renderApp('/link-discord#secret-token', en);

    await user.click(await screen.findByRole('link', { name: 'Go to my profile' }));
    await user.click(await screen.findByRole('button', { name: 'Unlink' }));
    await screen.findByText(/type \/link on Discord/);
    previews();
    router.history.back();

    expect(await screen.findByRole('button', { name: 'Confirm' })).toBeInTheDocument();
  });

  it('asks for a new address when the request is gone', async () => {
    server.use(signedIn(), gone(getPreviewDiscordLinkUrl()));
    renderApp('/link-discord#old-token', en);

    expect(await screen.findByText(goneText)).toBeInTheDocument();
    expect(sessionStorage).toHaveLength(0);
  });

  it('asks for a new address when the request goes while the page is open', async () => {
    server.use(signedIn(), gone(getConfirmDiscordLinkUrl()));
    previews();
    const { user } = renderApp('/link-discord#secret-token', en);

    await user.click(await screen.findByRole('button', { name: 'Confirm' }));

    expect(await screen.findByText(goneText)).toBeInTheDocument();
  });

  it('asks for a new address without a token', async () => {
    server.use(signedIn());
    renderApp('/link-discord', en);

    expect(await screen.findByText(goneText)).toBeInTheDocument();
  });

  it('keeps the token through sign-in, out of every address', async () => {
    server.use(signedOut());
    const first = renderApp('/link-discord#secret-token', en);
    const google = await screen.findByRole('link', { name: 'Continue with Google' });
    expect(google.getAttribute('href')).not.toContain('secret-token');
    expect(first.router.state.location.pathname).toBe('/login');
    expect(first.router.state.location.href).not.toContain('secret-token');
    first.unmount();

    // Google signs the User in and the API sends them to `/` in the same tab.
    server.use(signedIn());
    const previewed = previews();
    const { router } = renderApp('/', en);

    expect(await screen.findByText(/^Lea, on Discord/)).toBeInTheDocument();
    expect(router.state.location.href).toBe('/link-discord');
    expect(previewed).toEqual([{ token: 'secret-token' }]);
  });

  it('keeps the token through the display-name step', async () => {
    server.use(signedIn({ display_name: null }));
    const { router } = renderApp('/link-discord#secret-token', en);

    await waitFor(() => {
      expect(router.state.location.href).toBe('/display-name');
    });
    expect(sessionStorage.getItem('shelf.returnPath')).toBe('/link-discord');
    expect(sessionStorage.getItem('shelf.discordLinkRequest')).toBe('secret-token');
  });

  it('forgets the token of a visitor who gave up signing in', async () => {
    server.use(signedOut());
    sessionStorage.setItem('shelf.discordLinkRequest', 'secret-token');
    renderApp('/login', en);

    await screen.findByRole('link', { name: 'Continue with Google' });
    expect(sessionStorage).toHaveLength(0);
  });
});

describe('A refused Confirm', () => {
  it('is said no longer once Cancel is refused too', async () => {
    const confirmUrl = apiUrl(getConfirmDiscordLinkUrl());
    const cancelUrl = apiUrl(getCancelDiscordLinkUrl());
    const busy = aProblem(503, 'unavailable');
    const conflict = aProblem(409, 'conflict');
    server.use(
      signedIn(),
      http.post(confirmUrl, () => problemResponse(busy)),
      http.post(cancelUrl, () => problemResponse(conflict)),
    );
    previews();
    const { user } = renderApp('/link-discord#secret-token', en);

    await user.click(await screen.findByRole('button', { name: 'Confirm' }));
    const alert = await screen.findByRole('alert');
    const first = alert.textContent;
    await user.click(screen.getByRole('button', { name: 'Cancel' }));

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).not.toBe(first);
    });
  });
});
