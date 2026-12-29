import { onlineManager } from '@tanstack/react-query';

import { act, screen, waitFor } from '@testing-library/react';
import { userEvent } from '@testing-library/user-event';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { getGetMeUrl, getHealthzUrl, getPreviewDiscordLinkUrl, type Me, type Problem } from '@shelf/contract';

import { aMe, apiUrl, aProblem, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const outage = () => aProblem(503, 'unavailable');
const signedOut = () => aProblem(401, 'unauthenticated');

/** An API whose `GET /me` and `GET /healthz` can be changed as the test goes; counts what was asked. */
function api(me: Me | Problem | 'network' = outage()) {
  const state = { me, healthy: false, healthChecks: 0 };
  const meUrl = apiUrl(getGetMeUrl());
  const healthUrl = apiUrl(getHealthzUrl());
  server.use(
    http.get(meUrl, () => {
      if (state.me === 'network') return HttpResponse.error();
      return 'code' in state.me ? problemResponse(state.me) : HttpResponse.json(state.me);
    }),
    http.get(healthUrl, () => {
      state.healthChecks++;
      return state.healthy ? HttpResponse.json({ status: 'ok' }) : HttpResponse.error();
    }),
  );
  return state;
}

const later = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const cantReach = () => screen.findByRole('heading', { name: 'Can’t reach Hexbound' });
const home = () => screen.findByRole('heading', { name: 'Reading' });
const user = () => userEvent.setup({ advanceTimers: (ms) => vi.advanceTimersByTime(ms) });

// The guard retries `GET /me` after a real second before giving up: the default 5 s is too tight.
vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

describe('when the API cannot say who is signed in', () => {
  it.each([
    ['the API answers 503', outage()],
    ['the API answers 500', aProblem(500, 'internal')],
    ['the API answers 429', aProblem(429, 'rate_limited')],
    ['there is no network', 'network' as const],
  ])('%s: shows "can\'t reach Hexbound" at the address asked for', async (_, answer) => {
    api(answer);
    const { router } = renderApp('/?shelf=2', en);

    expect(await cantReach()).toBeInTheDocument();
    expect(router.state.location.href).toBe('/?shelf=2');
  });

  it('says it in French', async () => {
    api();
    renderApp('/');

    expect(await screen.findByRole('heading', { name: 'Impossible de joindre Hexbound' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Réessayer' })).toBeInTheDocument();
  });

  it('shows it when the browser knows it is offline', async () => {
    api('network');
    onlineManager.setOnline(false);
    try {
      renderApp('/', en);

      expect(await cantReach()).toBeInTheDocument();
    } finally {
      onlineManager.setOnline(true);
    }
  });

  it('"Try again" lands on the address asked for once it works', async () => {
    const state = api();
    const { router } = renderApp('/?shelf=2', en);
    await cantReach();

    state.me = aMe({ language: 'en' });
    await user().click(screen.getByRole('button', { name: 'Try again' }));

    expect(await home()).toBeInTheDocument();
    expect(router.state.location.href).toBe('/?shelf=2');
  });

  it('"Try again" that fails keeps the screen', async () => {
    api();
    renderApp('/', en);
    await cantReach();

    await user().click(screen.getByRole('button', { name: 'Try again' }));

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled();
    });
    expect(screen.getByRole('heading', { name: 'Can’t reach Hexbound' })).toBeInTheDocument();
  });

  it('retries by itself when GET /healthz answers, asked at intervals, then stops asking', async () => {
    const state = api();
    const { router } = renderApp('/?shelf=2', en);
    await cantReach();

    // No answer: asked again and again, and the screen stays.
    await later(25_000);
    expect(state.healthChecks).toBe(2);

    state.me = aMe({ language: 'en' });
    state.healthy = true;
    await later(10_000);
    expect(await home()).toBeInTheDocument();
    expect(router.state.location.href).toBe('/?shelf=2');

    const checks = state.healthChecks;
    await later(60_000);
    expect(state.healthChecks).toBe(checks);
  });

  it('stays up when GET /healthz answers but the retry still fails', async () => {
    const state = api();
    state.healthy = true;
    renderApp('/', en);
    const heading = await cantReach();

    await later(35_000);

    expect(state.healthChecks).toBeGreaterThanOrEqual(3);
    // The very same element: never swapped for a loading state in between.
    expect(heading).toBeInTheDocument();

    state.me = aMe({ language: 'en' });
    await later(10_000);
    expect(await home()).toBeInTheDocument();
  });

  it('stops asking once the screen is gone', async () => {
    const state = api();
    const { unmount } = renderApp('/', en);
    await cantReach();

    unmount();
    await later(60_000);

    expect(state.healthChecks).toBe(0);
  });

  it('goes to sign-in if the retry finds nobody signed in, keeping the address', async () => {
    const state = api();
    const { router } = renderApp('/?shelf=2', en);
    await cantReach();

    state.me = signedOut();
    await user().click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ redirect: '/?shelf=2' });
  });

  it('recovers on the display-name step', async () => {
    const state = api();
    const { router } = renderApp('/display-name', en);
    await cantReach();

    state.me = aMe({ display_name: null });
    await user().click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('heading', { name: 'Choose your display name' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/display-name');
  });

  it('keeps the token of /link-discord through the outage', async () => {
    const state = api();
    const sent: unknown[] = [];
    const previewUrl = apiUrl(getPreviewDiscordLinkUrl());
    server.use(
      http.post(previewUrl, async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json({ discord_name: 'Lea', user_linked: false, discord_linked: false });
      }),
    );
    const { router } = renderApp('/link-discord#secret-token', en);
    await cantReach();
    expect(router.state.location.href).toBe('/link-discord');

    state.me = aMe({ language: 'en' });
    await user().click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByText(/^Lea, on Discord/)).toBeInTheDocument();
    expect(sent).toEqual([{ token: 'secret-token' }]);
  });
});

describe('when the API answers', () => {
  it('never asks GET /healthz', async () => {
    const state = api(aMe({ language: 'en' }));
    renderApp('/', en);
    await home();

    await later(60_000);

    expect(state.healthChecks).toBe(0);
  });

  it('/login shows at once and never shows the screen, even when GET /me fails', async () => {
    const state = api();
    renderApp('/login', en);

    expect(await screen.findByRole('link', { name: 'Continue with Google' })).toBeInTheDocument();
    await later(60_000);

    expect(screen.queryByRole('heading', { name: 'Can’t reach Hexbound' })).not.toBeInTheDocument();
    expect(state.healthChecks).toBe(0);
  });
});
