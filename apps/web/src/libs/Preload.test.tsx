import { screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import {
  getGetAuthorUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getGetSeriesUrl,
  getListLibraryItemsUrl,
  getViewLibraryUrl,
} from '@shelf/contract';

import { aHold, aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { graceId } from '@/test/member-library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
// What `quietBook` and `quietMeeting` answer for (`@/test/member-pages`).
const bookId = '01936f7e-0000-7000-8000-0000000000b1';
const authorId = '01936f7e-0000-7000-8000-0000000000a1';
const seriesId = '01936f7e-0000-7000-8000-0000000000e1';
const meetingId = '01936f7e-0000-7000-8000-0000000000c1';

/** Every path asked of the API since the last `asked.length = 0`. */
const asked: string[] = [];
const note = ({ request }: { request: Request }) => {
  asked.push(new URL(request.url).pathname);
};
const path = (url: string) => new URL(apiUrl(url)).pathname;
const timesAsked = (url: string) => asked.filter((other) => other === path(url)).length;

beforeEach(() => {
  asked.length = 0;
  server.use(meHandler(aMe({ language: 'en' })));
  server.events.on('request:start', note);
});
afterEach(() => {
  server.events.removeListener('request:start', note);
});

const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
/** Time for a request nobody should make to be made all the same. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 100));

/** A page that reads none of what the pages preloaded here show. */
async function aStartingPage() {
  fakeLibrary();
  const app = renderApp('/library/add/manual', en);
  await heading('Add by hand');
  await settle();
  asked.length = 0;
  return app;
}

describe('preloading a page', () => {
  it.each([
    ['a book', { to: '/books/$editionId', params: { editionId: bookId } }, [getGetEditionUrl(bookId)]],
    [
      'a book, in a member’s copy',
      { to: '/books/$editionId', params: { editionId: bookId }, search: { with: graceId } },
      [getGetEditionUrl(bookId), getViewLibraryUrl(graceId)],
    ],
    ['an Author', { to: '/authors/$authorId', params: { authorId } }, [getGetAuthorUrl(authorId)]],
    ['a Series', { to: '/series/$seriesId', params: { seriesId } }, [getGetSeriesUrl(seriesId)]],
    ['a Meeting', { to: '/meetings/$meetingId', params: { meetingId } }, [`/meetings/${meetingId}`]],
    ['a member’s Library', { to: '/libraries/$libraryId', params: { libraryId: graceId } }, [getViewLibraryUrl(graceId)]],
  ] as const)('of %s asks its main read, and nothing else', async (_, to, reads) => {
    const { router } = await aStartingPage();

    await router.preloadRoute(to);
    await settle();

    expect(asked).toHaveLength(reads.length);
    expect(asked).toEqual(expect.arrayContaining(reads.map((read) => path(read))));
  });

  it('then opening it asks the read once', async () => {
    const { user } = renderApp('/group', en);

    const link = await screen.findByRole('link', { name: /Grace/ });
    await user.hover(link);
    await waitFor(() => {
      expect(timesAsked(getViewLibraryUrl(graceId))).toBe(1);
    });
    await user.click(link);
    await heading('Grace');

    expect(timesAsked(getViewLibraryUrl(graceId))).toBe(1);
  });

  it('then opening a book asks its read once', async () => {
    aListedBook();
    const { user } = renderApp(`/series/${seriesId}`, en);
    await heading('Patternist');
    const link = await screen.findByRole('link', { name: /Kindred/ });

    await user.hover(link);
    await settle();
    await user.click(link);
    await heading('Kindred');

    // Held from the Series page, so the hover asked nothing and opening it asked once.
    expect(timesAsked(getGetEditionUrl(bookId))).toBe(1);
  });

  it('of a book that fails leaves the screen as it is, and the page then says so', async () => {
    const editionUrl = apiUrl(getGetEditionUrl(bookId));
    const refusal = aProblem(500, 'internal');
    server.use(http.get(editionUrl, () => problemResponse(refusal)));
    const { router } = await aStartingPage();

    await router.preloadRoute({ to: '/books/$editionId', params: { editionId: bookId } });
    await waitFor(() => {
      expect(timesAsked(getGetEditionUrl(bookId))).toBeGreaterThan(0);
    });
    expect(router.state.location.pathname).toBe('/library/add/manual');
    expect(screen.getByRole('heading', { level: 1, name: 'Add by hand' })).toBeInTheDocument();

    await router.navigate({ to: '/books/$editionId', params: { editionId: bookId } });
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeInTheDocument();
  });

  it.each([
    ['is not there', 404, 'not_found', () => screen.findByRole('heading', { name: 'Page not found' })],
    ['fails', 500, 'internal', () => screen.findByRole('button', { name: 'Try again' })],
  ] as const)('that %s leaves the screen as it is, and the page then says so', async (_, status, code, said) => {
    const viewUrl = apiUrl(getViewLibraryUrl(':id'));
    const refusal = aProblem(status, code);
    server.use(http.get(viewUrl, () => problemResponse(refusal)));
    const { router, user } = renderApp('/group', en);
    const link = await screen.findByRole('link', { name: /Grace/ });

    await user.hover(link);
    await waitFor(() => {
      expect(timesAsked(getViewLibraryUrl(graceId))).toBeGreaterThan(0);
    });
    await settle();
    expect(router.state.location.pathname).toBe('/group');
    expect(screen.getByRole('heading', { level: 1, name: 'The group' })).toBeInTheDocument();

    await user.click(link);
    expect(await said()).toBeInTheDocument();
  });
});

/** A book of yours, with its Author and Series pages listing it, and its own read held back. */
function aListedBook(answer: 'held' | 'gone' = 'held') {
  const item = anItem('Kindred');
  const edition = { ...item.edition, id: bookId, authors: [], series: [] };
  const hold = aHold();
  const authorPage = { id: authorId, name: 'Octavia Butler', editions: [edition] };
  const seriesPage = { id: seriesId, name: 'Patternist', rows: [{ position: 1, editions: [{ edition }] }] };
  const authorUrl = apiUrl(getGetAuthorUrl(authorId));
  const seriesUrl = apiUrl(getGetSeriesUrl(seriesId));
  const itemsUrl = apiUrl(getListLibraryItemsUrl());
  const holdersUrl = apiUrl(getGetEditionHoldersUrl(bookId));
  const editionUrl = apiUrl(getGetEditionUrl(bookId));
  const gone = aProblem(404, 'not_found');
  server.use(
    http.get(authorUrl, () => HttpResponse.json(authorPage)),
    http.get(seriesUrl, () => HttpResponse.json(seriesPage)),
    http.get(itemsUrl, () => HttpResponse.json([{ ...item, edition }])),
    http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
    http.get(editionUrl, async () => {
      if (answer === 'gone') return problemResponse(gone);
      await hold.released;
      return HttpResponse.json(edition);
    }),
  );
  return { item, hold };
}

describe('a book some page has already listed', () => {
  it.each([
    ['its Author’s', `/authors/${authorId}`, 'Octavia Butler'],
    ['its Series’', `/series/${seriesId}`, 'Patternist'],
    ['your Library', '/library', 'My library'],
  ])('is drawn at once from %s page, while it is read again', async (_, from, title) => {
    const { hold } = aListedBook();
    const { router, user } = renderApp(from, en);
    await heading(title);
    const link = await screen.findByRole('link', { name: /Kindred/ });

    await router.preloadRoute({ to: '/books/$editionId', params: { editionId: bookId } });
    await settle();
    expect(timesAsked(getGetEditionUrl(bookId))).toBe(0);

    await user.click(link);
    expect(await heading('Kindred')).toBeInTheDocument();
    await waitFor(() => {
      expect(timesAsked(getGetEditionUrl(bookId))).toBe(1);
    });
    hold.release();
  });

  it('that has gone since says it is not there', async () => {
    aListedBook('gone');
    const { user } = renderApp(`/authors/${authorId}`, en);
    await heading('Octavia Butler');

    await user.click(await screen.findByRole('link', { name: /Kindred/ }));

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
  });
});
