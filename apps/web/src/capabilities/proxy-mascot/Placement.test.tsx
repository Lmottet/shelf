import { createRoot } from 'react-dom/client';

import { screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it, onTestFinished, vi } from 'vitest';

import { getListGuildsUrl, getListSongsUrl } from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

import { FrameProxy } from './FrameProxy';
import { LargeProxy } from './LargeProxy';

/** Each Proxy on the page, by where it is: in the `frame`, or `large`. */
const spots = () =>
  Array.from(document.querySelectorAll('[data-slot="proxy-mascot"]'), (cat) => cat.closest<HTMLElement>('[data-spot]')?.dataset['spot']);

function show(path: string, role: 'admin' | 'member' = 'member') {
  server.use(meHandler(aMe({ language: 'en', role })));
  return renderApp(path, { languages: ['en'] });
}

const notFound = () => screen.findByRole('heading', { name: 'Page not found' });

const emptyList = (url: string) => http.get(apiUrl(url), () => HttpResponse.json([]));

describe('where Proxy sits', () => {
  it('is in the frame of a signed-in page', async () => {
    show('/');

    await screen.findByRole('banner');

    expect(spots()).toEqual(['frame']);
  });

  it.each([
    ['a wrong address inside the frame', '/library/nope/nope'],
    ['a wrong address outside the frame', '/no-such-page'],
    ['an Admin address, for someone who is not one', '/admin/discord'],
  ])('is large, and alone, on %s', async (_, path) => {
    show(path);

    await notFound();

    expect(spots()).toEqual(['large']);
  });

  it('comes back to the frame on leaving a wrong address', async () => {
    const { user } = show('/library/nope/nope');

    await user.click(await screen.findByRole('link', { name: 'Back to home' }));

    await waitFor(() => {
      expect(spots()).toEqual(['frame']);
    });
  });

  it('is large on sign-in', async () => {
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    renderApp('/login', { languages: ['en'] });

    await screen.findByRole('link', { name: 'Continue with Google' });

    expect(spots()).toEqual(['large']);
  });

  it('stays as he is where one thing is missing from a page', async () => {
    server.use(emptyList(getListGuildsUrl()), emptyList(getListSongsUrl()));
    show('/admin/discord/songs/song-gone', 'admin');

    await notFound();

    expect(spots()).toEqual(['frame']);
  });
});

describe('the first paint', () => {
  // As at a wrong address loaded directly, where the frame and the large one arrive at once. `act`,
  // which the other tests render in, runs every effect before anyone can look: not here.
  it('never has both', async () => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', false);
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    const seen: number[] = [];
    const watcher = new MutationObserver(() => {
      seen.push(host.querySelectorAll('[data-spot]').length);
    });
    watcher.observe(host, { childList: true, subtree: true });
    onTestFinished(() => {
      watcher.disconnect();
      root.unmount();
      host.remove();
      vi.unstubAllGlobals();
    });

    root.render(
      <>
        <LargeProxy />
        <FrameProxy />
      </>,
    );
    await vi.waitFor(() => {
      expect(seen).not.toEqual([]);
    });

    expect(seen[0]).toBe(1);
  });
});
