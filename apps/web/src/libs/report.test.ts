import { captureException, captureMessage } from '@sentry/react';
import { act, screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import { getGetMeUrl, getListGuildsUrl, getPreviewDiscordLinkUrl, getUpdateMeUrl, type Guild } from '@shelf/contract';
import { ApiError } from '@shelf/shared';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { startTestReporting } from '@/test/reporting';
import { server } from '@/test/server';

const me = aMe({ role: 'admin', language: 'en' });
const admin = () => meHandler(me);
const guildsPath = '/admin/discord';
const guildsRoute = '/_authenticated/_frame/admin/discord/';

function guilds(answer: () => Response, asked: unknown[] = []) {
  return http.get(apiUrl(getListGuildsUrl()), () => {
    asked.push(true);
    return answer();
  });
}

const noGuilds = () => HttpResponse.json([] satisfies Guild[]);
/** An answer the screen cannot draw: it crashes while rendering. */
const nonsense = () => HttpResponse.json({ note: 'Ursule’s' });
const failing = (status: number, code: Parameters<typeof aProblem>[1]) => () =>
  problemResponse(aProblem(status, code, { detail: `bo@example.com wrote "my private note"`, request_id: 'req-500' }));

const unavailable = () => problemResponse(aProblem(503, 'unavailable'));

/** An answer that is no Problem. */
const htmlFailure = () => new HttpResponse('<html>', { status: 500 });

function throwAtTop(error: unknown) {
  globalThis.onerror?.('boom', 'https://shelf.test/assets/a.js', 1, 1, error as Error);
}

/** Lets whatever else was going to report do it: the absence of an event needs a moment. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 50));

describe('a screen that crashes', () => {
  it('says so, offers to try again, and is reported once with its route and User', async () => {
    const reports = startTestReporting();
    let answer = nonsense;
    server.use(
      admin(),
      guilds(() => answer()),
    );

    const { user } = renderApp(guildsPath, { languages: ['en'] });

    expect(await screen.findByRole('alert')).toHaveTextContent('Something went wrong');
    await settle();
    const events = await reports.sent();
    expect(events).toHaveLength(1);
    expect(events[0]).toMatchObject({ release: 'abc123', environment: 'production', tags: { route: guildsRoute } });
    expect(events[0]?.user).toEqual({ id: me.id });
    expect(events[0]?.exception?.values?.at(-1)?.type).toBe('TypeError');
    expect(events[0]?.exception?.values?.at(-1)?.stacktrace?.frames?.length).toBeGreaterThan(0);

    answer = noGuilds;
    await user.click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('heading', { name: 'Guilds' })).toBeInTheDocument();
  });

  it('stays on the page when trying again while the API is away', async () => {
    let answer = nonsense;
    let isAway = false;
    const meUrl = apiUrl(getGetMeUrl());
    server.use(
      http.get(meUrl, () => (isAway ? HttpResponse.error() : HttpResponse.json(me))),
      guilds(() => answer()),
    );

    const { user, router } = renderApp(guildsPath, { languages: ['en'] });
    await screen.findByRole('alert');
    isAway = true;
    answer = noGuilds;
    await user.click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('heading', { name: 'Guilds' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(guildsPath);
  });

  it('speaks French', async () => {
    server.use(meHandler(aMe({ role: 'admin' })), guilds(nonsense));

    renderApp(guildsPath);

    expect(await screen.findByRole('alert')).toHaveTextContent('Quelque chose n’a pas marché');
    expect(screen.getByRole('button', { name: 'Réessayer' })).toBeInTheDocument();
  });
});

describe('what the API answers', () => {
  it('reports a 500 once, after the retry, grouped by operation, with its request_id and nothing typed', async () => {
    const reports = startTestReporting();
    const asked: unknown[] = [];
    server.use(admin(), guilds(failing(500, 'internal'), asked));

    renderApp(guildsPath, { languages: ['en'] });

    await screen.findByRole('alert');
    await settle();
    expect(asked).toHaveLength(2);
    const events = await reports.sent();
    expect(events).toHaveLength(1);
    expect(events[0]).toMatchObject({
      fingerprint: ['api', 'GET /discord/guilds', '500', 'internal'],
      tags: { request_id: 'req-500', route: guildsRoute },
    });
    const payload = await reports.payload();
    for (const personal of ['bo@example.com', 'private note', me.email, me.google_name, me.display_name ?? '']) {
      expect(payload).not.toContain(personal);
    }
    expect(Object.keys(events[0] ?? {})).not.toContain('request');
    expect(Object.keys(events[0] ?? {})).not.toContain('breadcrumbs');
  });

  it.each([
    [401, 'unauthenticated'],
    [404, 'not_found'],
    [422, 'validation'],
    [502, 'upstream'],
    [503, 'unavailable'],
  ] as const)('does not report %i %s', async (status, code) => {
    const reports = startTestReporting();
    const asked: unknown[] = [];
    server.use(admin(), guilds(failing(status, code), asked));

    renderApp(guildsPath, { languages: ['en'] });

    await waitFor(() => {
      expect(asked.length).toBeGreaterThan(0);
    });
    await new Promise((resolve) => setTimeout(resolve, 1500));
    expect(await reports.sent()).toEqual([]);
  });

  it('does not report being offline', async () => {
    const reports = startTestReporting();
    server.use(
      admin(),
      guilds(() => HttpResponse.error()),
    );

    renderApp(guildsPath, { languages: ['en'] });

    await screen.findByRole('alert');
    await settle();
    expect(await reports.sent()).toEqual([]);
  });

  it('reports a failed change once', async () => {
    const reports = startTestReporting();
    const updateUrl = apiUrl(getUpdateMeUrl());
    server.use(admin(), http.patch(updateUrl, failing(500, 'internal')));

    const { user } = renderApp('/profile', { languages: ['en'] });
    await user.click(await screen.findByRole('button', { name: /Language/ }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'Français' }));

    await waitFor(async () => {
      expect(await reports.sent()).toHaveLength(1);
    });
    await settle();
    const events = await reports.sent();
    expect(events.map((event) => event.fingerprint)).toEqual([['api', 'PATCH /me', '500', 'internal']]);
  });

  it('reports a failed GET /me once, as the API answer it is', async () => {
    const reports = startTestReporting();
    server.use(meHandler(aProblem(500, 'internal')));

    renderApp(guildsPath, { languages: ['en'] });

    await screen.findByRole('heading', { name: 'Can’t reach Hexbound' }, { timeout: 4000 });
    await settle();
    expect(await reports.sent()).toMatchObject([{ fingerprint: ['api', 'GET /me', '500', 'internal'] }]);
  });

  it.each([
    ['the API is unavailable', unavailable],
    ['there is no network', () => HttpResponse.error()],
  ])('does not report that nobody can be told signed in when %s', async (_, answer) => {
    const reports = startTestReporting();
    const meUrl = apiUrl(getGetMeUrl());
    server.use(http.get(meUrl, answer));

    renderApp(guildsPath, { languages: ['en'] });

    await screen.findByRole('heading', { name: 'Can’t reach Hexbound' }, { timeout: 4000 });
    await settle();
    expect(await reports.sent()).toEqual([]);
  });

  it('reports two operations that fail alike, with no Problem body, as two', async () => {
    const reports = startTestReporting();
    const updateUrl = apiUrl(getUpdateMeUrl());
    server.use(admin(), guilds(htmlFailure), http.patch(updateUrl, htmlFailure));

    const { user, router } = renderApp(guildsPath, { languages: ['en'] });
    await screen.findByRole('alert');
    await act(() => router.navigate({ to: '/profile' }));
    await user.click(await screen.findByRole('button', { name: /Language/ }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'Français' }));

    await waitFor(async () => {
      expect(await reports.sent()).toHaveLength(2);
    });
  });

  it('never sends the token of a Link request', async () => {
    const reports = startTestReporting();
    const previewUrl = apiUrl(getPreviewDiscordLinkUrl());
    server.use(admin(), http.post(previewUrl, failing(500, 'internal')));

    renderApp('/link-discord#s3cr3t-token', { languages: ['en'] });

    await screen.findByRole('alert');
    await settle();
    expect(await reports.sent()).toMatchObject([{ tags: { route: '/link-discord' } }]);
    expect(await reports.payload()).not.toContain('s3cr3t-token');
  });
});

describe('what nothing else caught', () => {
  it('is reported once, however many ways it arrives', async () => {
    const reports = startTestReporting();
    const bug = new RangeError('cannot read "my private note" for bo@example.com');

    captureException(bug);
    throwAtTop(bug);

    const events = await reports.sent();
    expect(events).toHaveLength(1);
    expect(events[0]?.exception?.values?.[0]?.value).toBe('cannot read ? for ?');
  });

  it('is left alone when expected', async () => {
    const reports = startTestReporting();

    throwAtTop(new ApiError({ kind: 'network', cause: new TypeError('Failed to fetch') }));

    expect(await reports.sent()).toEqual([]);
  });

  it('keeps nothing of a thrown value that is no Error', async () => {
    const reports = startTestReporting();

    captureException('my private note');
    captureException({ note: 'my private note' });

    expect(await reports.sent()).not.toEqual([]);
    expect(await reports.payload()).not.toContain('private note');
  });

  it('keeps a captured message, scrubbed', async () => {
    const reports = startTestReporting();

    captureMessage('no user bo@example.com');

    expect(await reports.sent()).toMatchObject([{ message: 'no user ?' }]);
  });

  it('says which browser and system, and never the user agent', async () => {
    const reports = startTestReporting();
    const userAgent = 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Mobile Safari/537.36';
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(userAgent);

    captureException(new RangeError('a bug'));

    expect(await reports.sent()).toMatchObject([{ tags: { browser_name: 'Chrome 141', os_name: 'Android' } }]);
    expect(await reports.payload()).not.toContain('Mozilla');
    vi.restoreAllMocks();
  });

  it('scrubs the cause too', async () => {
    const reports = startTestReporting();

    captureException(new Error('outer', { cause: new Error('no user bo@example.com') }));

    await expect(reports.sent()).resolves.toHaveLength(1);
    expect(await reports.payload()).not.toContain('bo@example.com');
  });
});
