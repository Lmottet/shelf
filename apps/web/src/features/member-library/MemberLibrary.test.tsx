import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import { getGetLibraryBadgesUrl, getGetLibraryStatsUrl, getListLibraryFinishedReadingsUrl, getViewLibraryUrl } from '@shelf/contract';
import type { FinishedReading, LibraryStats, LibraryView, OwnLibraryItem } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { noBadges, noStats } from '@/test/home';
import { anItem, fakeLibrary } from '@/test/library';
import { aLibraryView, graceId } from '@/test/member-library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const address = `/libraries/${graceId}`;

const viewUrl = apiUrl(getViewLibraryUrl(graceId));
const badgesUrl = apiUrl(getGetLibraryBadgesUrl(graceId));
const finishedUrl = apiUrl(getListLibraryFinishedReadingsUrl(graceId));
const notFound = () => problemResponse(aProblem(404, 'not_found'));
const missingHandler = http.get(viewUrl, notFound);
const badges = () => HttpResponse.json(noBadges);
const badgesHandler = http.get(badgesUrl, badges);
function finishedHandler(readings: FinishedReading[]) {
  const answer = () => HttpResponse.json(readings);
  return http.get(finishedUrl, answer);
}

const viewHandler = (view: LibraryView) => http.get(apiUrl(getViewLibraryUrl(graceId)), () => HttpResponse.json(view));
const statsHandler = (stats: Partial<LibraryStats>) =>
  http.get(apiUrl(getGetLibraryStatsUrl(graceId)), () => HttpResponse.json({ ...noStats, ...stats }));

function grace(...items: OwnLibraryItem[]) {
  server.use(viewHandler(aLibraryView('Grace', items)));
}

/** The books on the shelves, in order. */
const titles = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const tabs = async () =>
  within(await screen.findByRole('navigation', { name: 'Library sections' }))
    .getAllByRole('link')
    .map((link) => link.textContent);

beforeEach(() => {
  localStorage.clear();
});

describe('a member’s Library', () => {
  it('shows their books, the latest added first, read-only, with your marks', async () => {
    const shared = anItem('Kindred', { rating: 4 });
    fakeLibrary(shared);
    grace(shared, anItem('Piranesi'), anItem('Dune', { ownership: 'wishlist' }));
    renderApp(address, en);

    expect(await screen.findByRole('heading', { level: 1, name: 'Grace' })).toBeVisible();
    expect(await screen.findByRole('link', { name: 'Kindred' })).toHaveAttribute('href', `/books/${shared.edition.id}?with=${graceId}`);
    expect(titles()).toEqual(['Piranesi', 'Kindred']);
    expect(screen.getByRole('img', { name: 'Their rating: 4 out of 5' })).toBeVisible();
    expect(await screen.findByText('You have it')).toBeVisible();
    expect(await tabs()).toEqual(['Books', 'Wishlist']);
  });

  it('leads with what they are reading, and leaves it out while searching', async () => {
    fakeLibrary();
    grace(anItem('Kindred', { reading: true }), anItem('Piranesi'));
    const { user } = renderApp(address, en);

    expect(await screen.findByRole('heading', { name: 'Reading now' })).toBeVisible();

    await user.type(screen.getByRole('searchbox'), 'pira');

    await waitFor(() => {
      expect(screen.queryByRole('heading', { name: 'Reading now' })).not.toBeInTheDocument();
    });
    expect(screen.getByRole('status')).toHaveTextContent('1 of 2');
  });

  it('can leave out the books you have too, keeping those only on your wishlist', async () => {
    const owned = anItem('Kindred');
    const wanted = anItem('Piranesi', { ownership: 'wishlist' });
    fakeLibrary(owned, wanted);
    grace(owned, { ...wanted, ownership: 'owned' });
    renderApp(`${address}?others=true`, en);

    expect(await screen.findByRole('link', { name: 'Piranesi' })).toBeVisible();
    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Kindred' })).not.toBeInTheDocument();
    });
  });

  it('blurs a spoiler tag until it is pressed', async () => {
    const item = anItem('Kindred', { tags: ['Ending'] });
    fakeLibrary();
    grace({ ...item, tags: item.tags.map((tag) => ({ ...tag, is_spoiler: true })) });
    const { user } = renderApp(address, en);

    const hidden = await screen.findByRole('button', { name: 'Show spoiler tag' });
    await user.click(hidden);

    expect(screen.getByText('Ending')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Show spoiler tag' })).not.toBeInTheDocument();
  });

  it('shows their wishlist on its own tab, and at the Library address when there is nothing else', async () => {
    fakeLibrary();
    grace(anItem('Dune', { ownership: 'wishlist' }));
    renderApp(address, en);

    expect(await screen.findByRole('link', { name: 'Dune' })).toBeVisible();
    expect(await tabs()).toEqual(['Wishlist']);
  });

  it('says so when there is no book at all', async () => {
    fakeLibrary();
    grace();
    renderApp(address, en);

    expect(await screen.findByText('No book here yet.')).toBeVisible();
    expect(screen.queryByRole('navigation', { name: 'Library sections' })).not.toBeInTheDocument();
  });

  it('goes to My library for your own id, at the same tab', async () => {
    fakeLibrary();
    server.use(viewHandler(aLibraryView('Ada', [], { is_own: true })));
    const { router } = renderApp(`${address}/wishlist`, en);

    // The page it lands on, not only its address: a page still loading would outlive the test.
    expect(await screen.findByRole('heading', { level: 1, name: 'My library' })).toBeVisible();
    expect(router.state.location.pathname).toBe('/library/wishlist');
  });

  it('says a Library that does not exist is not found', async () => {
    fakeLibrary();
    server.use(missingHandler);
    renderApp(address, en);

    expect(await screen.findByRole('heading', { name: /not found/i })).toBeVisible();
  });

  it('shows their stats read-only, with the books they finished', async () => {
    const book = anItem('Kindred');
    fakeLibrary();
    grace(book);
    const finished = [{ edition: book.edition, library_item_id: book.id, reading_id: 'r', finished_on: '2026-03-02', rating: 5 }];
    server.use(statsHandler({ books_finished: 1, pages_read: 300, minutes_listened: 90 }), badgesHandler, finishedHandler(finished));
    renderApp(`${address}/stats`, en);

    expect(await screen.findByRole('img', { name: 'Their rating: 5 out of 5' })).toBeVisible();
    expect(screen.queryByRole('button', { name: /goal/i })).not.toBeInTheDocument();
    expect(screen.getByText('1 h 30 listened. Where a book has a page count, this is already in the pages.')).toBeVisible();
    await waitFor(() => {
      expect(document.title).toContain('Stats · Grace');
    });
  });

  it('has no Stats tab when nothing is finished and no Badge is held', async () => {
    fakeLibrary();
    grace(anItem('Kindred'));
    renderApp(address, en);

    await screen.findByRole('link', { name: 'Kindred' });
    await waitFor(async () => {
      expect(await tabs()).toEqual(['Books']);
    });
  });
});
