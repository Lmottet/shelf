import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddLibraryItemUrl,
  getCreateReadingUrl,
  getGetAuthorUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getListLibraryItemsUrl,
} from '@shelf/contract';
import type { AddItem, AuthorPage, OwnLibraryItem } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const id = 'butler';
const authorUrl = apiUrl(getGetAuthorUrl(id));
const itemAddUrl = apiUrl(getAddLibraryItemUrl());
const itemsUrl = apiUrl(getListLibraryItemsUrl());

const authorHandler = (author: Partial<AuthorPage> = {}) =>
  http.get(authorUrl, () => HttpResponse.json({ id, name: 'Octavia Butler', editions: [], ...author }));

/** A book of hers you have, and one you don't. */
function books() {
  const mine = anItem('Kindred', { finished: '2026-01-02' });
  const other = anItem('Dawn');
  return { mine, other, editions: [mine.edition, { ...other.edition, publication_year: 1987, language: 'eng' }] };
}

describe('An Author', () => {
  it('lists their books with your mark, and offers the Wishlist on the others', async () => {
    const { mine, other, editions } = books();
    fakeLibrary(mine);
    server.use(authorHandler({ editions }));
    renderApp(`/authors/${id}`, en);

    expect(await screen.findByRole('heading', { level: 1, name: 'Octavia Butler' })).toBeVisible();
    expect(await screen.findByText('You · Finished')).toBeVisible();
    expect(screen.getByText('1987 · English')).toBeVisible();
    expect(screen.getByRole('link', { name: 'Dawn' })).toHaveAttribute('href', `/books/${other.edition.id}`);
    expect(screen.queryByRole('button', { name: 'Wishlist: Kindred' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Wishlist: Dawn' })).toBeVisible();
  });

  it('starts a book of yours from its row', async () => {
    const mine = anItem('Kindred');
    const held = fakeLibrary(mine);
    const startUrl = apiUrl(getCreateReadingUrl(mine.id));
    server.use(
      authorHandler({ editions: [mine.edition] }),
      http.post(startUrl, () => {
        held.items = [{ ...mine, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json({ id: 'r1' }, { status: 201 });
      }),
    );
    const { user } = renderApp(`/authors/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));

    expect(await screen.findByRole('button', { name: 'Finish Kindred' })).toBeVisible();
    expect(screen.getByText('You · Reading')).toBeVisible();
  });

  it('puts a book on your Wishlist in one press, and keeps your place', async () => {
    const { other, editions } = books();
    const held = fakeLibrary();
    const sent: AddItem[] = [];
    server.use(
      authorHandler({ editions: editions.slice(1) }),
      http.post(itemAddUrl, async ({ request }) => {
        sent.push((await request.json()) as AddItem);
        const added: OwnLibraryItem = { ...other, ownership: 'wishlist' };
        held.items = [added];
        return HttpResponse.json(added, { status: 201 });
      }),
    );
    const { user } = renderApp(`/authors/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Wishlist: Dawn' }));

    expect(await screen.findByText('On your Wishlist')).toBeVisible();
    expect(sent).toEqual([{ edition_id: other.edition.id, ownership: 'wishlist' }]);
    await waitFor(() => {
      expect(screen.getByRole('link', { name: 'Dawn' })).toHaveFocus();
    });
    expect(screen.getByRole('link', { name: 'Dawn' })).toHaveAccessibleDescription('On your Wishlist');
  });

  it('says why the Wishlist refused, by the button', async () => {
    const { editions } = books();
    fakeLibrary();
    server.use(
      authorHandler({ editions: editions.slice(1) }),
      http.post(itemAddUrl, () => problemResponse(aProblem(422, 'validation'))),
    );
    const { user } = renderApp(`/authors/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Wishlist: Dawn' }));

    expect(await screen.findByRole('alert')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Wishlist: Dawn' })).toBeEnabled();
  });

  it('still shows their books when yours fail to load, with no mark or Wishlist', async () => {
    const { editions } = books();
    fakeLibrary();
    server.use(
      authorHandler({ editions }),
      http.get(itemsUrl, () => problemResponse(aProblem(422, 'validation'))),
    );
    renderApp(`/authors/${id}`, en);

    expect(await screen.findByText('Your books didn’t load.')).toBeVisible();
    expect(screen.getByRole('link', { name: 'Kindred' })).toBeVisible();
    expect(screen.queryByRole('button', { name: /^Wishlist/ })).not.toBeInTheDocument();
  });

  it('keeps the list beside a book opened from it', async () => {
    const { other, editions } = books();
    fakeLibrary();
    const editionUrl = apiUrl(getGetEditionUrl(other.edition.id));
    const holdersUrl = apiUrl(getGetEditionHoldersUrl(other.edition.id));
    server.use(
      authorHandler({ editions }),
      http.get(editionUrl, () => HttpResponse.json(other.edition)),
      http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
    );
    const { user, router } = renderApp(`/authors/${id}`, en);

    await user.click(await screen.findByRole('link', { name: 'Dawn' }));

    const list = await screen.findByRole('navigation', { name: /list/i });
    expect(within(list).getByRole('link', { name: /Kindred/ })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(`/books/${other.edition.id}`);
  });

  it('says there is no book yet', async () => {
    fakeLibrary();
    server.use(authorHandler());
    renderApp(`/authors/${id}`, en);

    expect(await screen.findByText('No book here yet.')).toBeVisible();
  });

  it('is not found when the API has no such Author', async () => {
    fakeLibrary();
    server.use(http.get(authorUrl, () => problemResponse(aProblem(404, 'not_found'))));
    renderApp(`/authors/${id}`, en);

    expect(await screen.findByRole('link', { name: /home/i })).toBeVisible();
  });
});
