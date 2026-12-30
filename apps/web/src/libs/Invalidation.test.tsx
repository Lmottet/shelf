import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddLibraryItemUrl,
  getFillEditionLengthUrl,
  getGetAuthorUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getGetOwnLibraryBadgesUrl,
  getGetSeriesUrl,
  getListReadingsUrl,
  getStartSittingUrl,
  getViewLibraryUrl,
} from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { noBadges } from '@/test/home';
import { anItem, aReading, fakeLibrary, quotesAndLoans } from '@/test/library';
import { aLibraryView, graceId } from '@/test/member-library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
// The book, its Author and its Series that `quietBook` answers for (`@/test/member-pages`).
const bookId = '01936f7e-0000-7000-8000-0000000000b1';
const authorId = '01936f7e-0000-7000-8000-0000000000a1';
const seriesId = '01936f7e-0000-7000-8000-0000000000e1';

/** Answers `GET path` with `body`, and counts how often it was asked. */
function counted(path: string, body: object) {
  const asked = { times: 0 };
  server.use(
    http.get(apiUrl(path), () => {
      asked.times += 1;
      return HttpResponse.json(body);
    }),
  );
  return asked;
}

/** A book you are reading whose Length nobody gave, listed by its Author and in its Series. */
function aBookWithoutLength() {
  const item = anItem('Kindred', { reading: true, pages: null });
  fakeLibrary(item);
  server.use(...quotesAndLoans(item));
  const edition = item.edition;
  counted(getGetEditionHoldersUrl(edition.id), { owners: [], others: [], same_tome: [] });
  // Their percentages are worked out from the Length.
  const readings = counted(getListReadingsUrl(item.id), [aReading(item)]);
  counted(getGetEditionUrl(edition.id), edition);
  const author = counted(getGetAuthorUrl(authorId), { id: authorId, name: 'Octavia Butler', editions: [edition] });
  const series = counted(getGetSeriesUrl(seriesId), { id: seriesId, name: 'Patternist', rows: [] });
  return { item, author, series, readings };
}

const heading = (name: string) => screen.findByRole('heading', { level: 1, name });

describe('a read', () => {
  it('is not asked again by the next page that shows it within 30 seconds', async () => {
    const { author } = aBookWithoutLength();
    const { router } = renderApp(`/authors/${authorId}`, en);
    await heading('Octavia Butler');

    await router.navigate({ to: '/library' });
    await heading('My library');
    await router.navigate({ to: '/authors/$authorId', params: { authorId } });
    await heading('Octavia Butler');

    expect(author.times).toBe(1);
  });
});

describe('after a change', () => {
  it('reads your Badges again once the timer is started', async () => {
    const item = anItem('Kindred', { reading: true });
    fakeLibrary(item);
    const badges = counted(getGetOwnLibraryBadgesUrl(), noBadges);
    const startUrl = apiUrl(getStartSittingUrl(':id', ':readingId'));
    const sitting = { id: 's', started_at: new Date().toISOString(), ended_at: null };
    server.use(http.post(startUrl, () => HttpResponse.json(sitting, { status: 201 })));
    const { router, user } = renderApp('/stats', en);
    await waitFor(() => {
      expect(badges.times).toBe(1);
    });

    await router.navigate({ to: '/' });
    await user.click(await screen.findByRole('button', { name: 'Start timer: Kindred' }));
    await router.navigate({ to: '/stats' });

    await waitFor(() => {
      expect(badges.times).toBe(2);
    });
  });

  it('reads who holds the book again, and your Library as members see it', async () => {
    const item = anItem('Kindred');
    const edition = { ...item.edition, id: bookId };
    const held = fakeLibrary();
    server.use(...quotesAndLoans(item));
    counted(getListReadingsUrl(item.id), []);
    const holders = counted(getGetEditionHoldersUrl(bookId), { owners: [], others: [], same_tome: [] });
    const view = counted(getViewLibraryUrl(graceId), aLibraryView('Grace', []));
    counted(getGetAuthorUrl(authorId), { id: authorId, name: 'Octavia Butler', editions: [edition] });
    const itemAddUrl = apiUrl(getAddLibraryItemUrl());
    server.use(
      http.post(itemAddUrl, () => {
        const added = { ...item, edition, ownership: 'wishlist' as const };
        held.items = [added];
        return HttpResponse.json(added, { status: 201 });
      }),
    );
    const { router, user } = renderApp(`/libraries/${graceId}`, en);
    await heading('Grace');
    await router.navigate({ to: '/books/$editionId', params: { editionId: bookId } });
    await waitFor(() => {
      expect(holders.times).toBe(1);
    });
    await router.navigate({ to: '/authors/$authorId', params: { authorId } });

    await user.click(await screen.findByRole('button', { name: 'Wishlist: Kindred' }));
    await screen.findByText('On your wishlist');

    await router.navigate({ to: '/books/$editionId', params: { editionId: bookId } });
    await waitFor(() => {
      expect(holders.times).toBe(2);
    });
    await router.navigate({ to: '/libraries/$libraryId', params: { libraryId: graceId } });
    await waitFor(() => {
      expect(view.times).toBe(2);
    });
  });

  it.each([
    ['saved', () => HttpResponse.json({})],
    ['refused', () => problemResponse(aProblem(422, 'validation'))],
  ])('reads the Author and the Series again once a Length is %s', async (outcome, answer) => {
    const { item, author, series, readings } = aBookWithoutLength();
    let isAnswered = false;
    const fillUrl = apiUrl(getFillEditionLengthUrl(item.edition.id));
    server.use(
      http.all(fillUrl, () => {
        isAnswered = true;
        return answer();
      }),
    );
    const { router, user } = renderApp(`/authors/${authorId}`, en);
    await heading('Octavia Butler');
    await router.navigate({ to: '/series/$seriesId', params: { seriesId } });
    await heading('Patternist');
    await router.navigate({ to: '/books/$editionId', params: { editionId: item.edition.id } });

    await user.click(await screen.findByRole('button', { name: 'Add the page count' }));
    const count = screen.getByRole('spinbutton', { name: 'Page count' });
    await user.type(count, '320');
    await user.click(within(count.closest('form') as HTMLElement).getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(isAnswered).toBe(true);
    });
    // A refused form keeps what was typed: leave it before leaving the page.
    if (outcome === 'refused') {
      await screen.findByRole('alert');
      await user.click(within(screen.getByRole('alert').closest('form') as HTMLElement).getByRole('button', { name: 'Cancel' }));
    }

    await waitFor(() => {
      expect(readings.times).toBe(2);
    });

    await router.navigate({ to: '/authors/$authorId', params: { authorId } });
    await waitFor(() => {
      expect(author.times).toBe(2);
    });
    await router.navigate({ to: '/series/$seriesId', params: { seriesId } });
    await waitFor(() => {
      expect(series.times).toBe(2);
    });
  });
});
