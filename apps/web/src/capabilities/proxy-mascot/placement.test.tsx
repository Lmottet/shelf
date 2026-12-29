import { screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getListGuildsUrl, getListSongsUrl } from '@shelf/contract';

import { aMe, apiUrl, aProblem, meHandler } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

/** Each Proxy on the page, by where it is: in the `frame`, or `large`. */
const spots = () =>
  Array.from(document.querySelectorAll('[data-slot="proxy-mascot"]'), (cat) => cat.closest<HTMLElement>('[data-spot]')?.dataset['spot']);

function show(path: string, role: 'admin' | 'member' = 'member') {
  server.use(meHandler(aMe({ language: 'en', role })));
  return renderApp(path, { languages: ['en'] });
}

const notFound = () => screen.findByRole('heading', { name: 'Page not found' });

describe('where Proxy sits', () => {
  it('is in the frame of a signed-in page', async () => {
    show('/');

    await screen.findByRole('banner');

    expect(spots()).toEqual(['frame']);
  });

  it('is large, and alone, on a wrong address inside the frame', async () => {
    show('/library/nope/nope');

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

  it('is large on a wrong address outside the frame', async () => {
    show('/no-such-page');

    await notFound();

    expect(spots()).toEqual(['large']);
  });

  it('is large, and alone, on an Admin address for someone who is not one', async () => {
    show('/admin/discord');

    await notFound();

    expect(spots()).toEqual(['large']);
  });

  it('is large on sign-in', async () => {
    server.use(meHandler(aProblem(401, 'unauthenticated')));
    renderApp('/login', { languages: ['en'] });

    await screen.findByRole('link', { name: 'Sign in with Google' });

    expect(spots()).toEqual(['large']);
  });

  it('stays as he is where one thing is missing from a page', async () => {
    server.use(
      http.get(apiUrl(getListGuildsUrl()), () => HttpResponse.json([])),
      http.get(apiUrl(getListSongsUrl()), () => HttpResponse.json([])),
    );
    show('/admin/discord/songs/song-gone', 'admin');

    await notFound();

    expect(spots()).toEqual(['frame']);
  });
});
