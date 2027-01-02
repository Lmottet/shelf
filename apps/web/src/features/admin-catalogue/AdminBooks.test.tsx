import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCorrectEditionUrl,
  getCreateSeriesUrl,
  getGetEditionUrl,
  getSearchAuthorsUrl,
  getSearchEditionsUrl,
  getSearchSeriesUrl,
  getSetEditionSeriesUrl,
} from '@shelf/contract';
import type { CorrectEdition, Edition, SeriesPlace } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { anItem } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

const aBook = (id: string, title: string, over: Partial<Edition> = {}): Edition => ({
  ...anItem(title).edition,
  id,
  is_manual: false,
  source: 'open_library',
  isbn13: '9780441172719',
  publication_year: 1965,
  language: 'eng',
  authors: [{ id: 'herbert', name: 'Frank Herbert' }],
  ...over,
});

const byHand = () => aBook('zine', 'Zine', { is_manual: true, source: 'manual', isbn13: null });

const notFound = () => problemResponse(aProblem(404, 'not_found'));
/** A contract path for any text searched. */
const searchUrl = (url: string) => apiUrl(url.replace(/\?.*/, ''));
const editionsUrl = searchUrl(getSearchEditionsUrl({ q: '' }));
const authorsUrl = searchUrl(getSearchAuthorsUrl({ q: '' }));
const seriesUrl = searchUrl(getSearchSeriesUrl({ q: '' }));
const editionPath = getGetEditionUrl(':id');
const correctionPath = getCorrectEditionUrl(':id');
const placePath = getSetEditionSeriesUrl(':id', ':seriesId');
const seriesCreationPath = apiUrl(getCreateSeriesUrl());

const AUTHOR_NAMES: Record<string, string> = { herbert: 'Frank Herbert', brian: 'Brian Herbert' };

/** The book as the API answers it once corrected. */
function corrected(book: Edition, change: CorrectEdition): Edition {
  const authors = change.authors?.map((author) =>
    'id' in author ? { id: author.id, name: AUTHOR_NAMES[author.id] ?? author.id } : { id: 'new', name: author.name },
  );
  return { ...book, ...change, authors: authors ?? book.authors } as Edition;
}

/** An API holding books, and what was sent to it. */
function fakeApi(books: Edition[], { more = false, takesIsbn = true } = {}) {
  const held = { books, sent: [] as CorrectEdition[], searched: [] as string[], places: [] as SeriesPlace[] };
  const find = (id: unknown) => held.books.find((book) => book.id === id);
  const replace = (next: Edition) => {
    held.books = held.books.map((book) => (book.id === next.id ? next : book));
  };

  server.use(
    meHandler(aMe({ language: 'en', role: 'admin' })),
    http.get(editionsUrl, ({ request }) => {
      const q = new URL(request.url).searchParams.get('q') ?? '';
      held.searched.push(q);
      const editions = held.books.filter((book) => book.title.toLowerCase().includes(q.toLowerCase()));
      return HttpResponse.json({ editions, more });
    }),
    http.get(apiUrl(editionPath), ({ params: { id } }) => {
      const book = find(id);
      return book ? HttpResponse.json(book) : notFound();
    }),
    http.patch(apiUrl(correctionPath), async ({ request, params: { id } }) => {
      const change = (await request.json()) as CorrectEdition;
      held.sent.push(change);
      const book = find(id);
      if (!book) return notFound();
      if (!takesIsbn && change.isbn13) return problemResponse(aProblem(409, 'conflict'));
      const saved = corrected(book, change);
      replace(saved);
      return HttpResponse.json(saved);
    }),
    http.get(authorsUrl, () => HttpResponse.json([{ id: 'brian', name: 'Brian Herbert' }])),
    http.get(seriesUrl, () => HttpResponse.json([{ id: 'dune', name: 'Dune saga' }])),
    http.post(seriesCreationPath, () => HttpResponse.json({ id: 'dune', name: 'Dune saga' })),
    http.put(apiUrl(placePath), async ({ request, params: { id, seriesId } }) => {
      const place = (await request.json()) as SeriesPlace;
      held.places.push(place);
      const book = find(id);
      if (book) replace({ ...book, series: [{ series_id: String(seriesId), name: 'Dune saga', position: place.position }] });
      return new HttpResponse(null, { status: 204 });
    }),
  );
  return held;
}

const open = (id: string) => renderApp(`/admin/catalogue/books/${id}`, en);
const field = (name: string) => screen.findByRole('textbox', { name });
const save = (user: ReturnType<typeof renderApp>['user']) => user.click(screen.getByRole('button', { name: 'Save' }));

describe('the Admin books search', () => {
  it('asks nothing until something is typed, keeps it in the address and says what tells books apart', async () => {
    const api = fakeApi([aBook('dune', 'Dune'), byHand()]);
    const { router, user } = renderApp('/admin/catalogue/books', en);

    const search = await screen.findByRole('searchbox', { name: 'Search books by title, author or ISBN' });
    expect(api.searched).toEqual([]);

    await user.type(search, 'zi');

    const results = await screen.findByRole('region', { name: 'Results' });
    expect(within(results).getByRole('link', { name: 'Zine' })).toBeInTheDocument();
    expect(results).toHaveTextContent('Frank Herbert');
    expect(results).toHaveTextContent(/1965 · English · .* · Added by hand/);
    expect(router.state.location.search).toEqual({ q: 'zi' });
  });

  it('says when nothing is found', async () => {
    fakeApi([]);
    renderApp('/admin/catalogue/books?q=nothing', en);

    expect(await screen.findByText('No book found.')).toBeInTheDocument();
  });

  it('says when there are more than it lists', async () => {
    fakeApi([aBook('dune', 'Dune')], { more: true });
    renderApp('/admin/catalogue/books?q=dune', en);

    expect(await screen.findByText(/Only the first 1 are shown/)).toBeInTheDocument();
  });

  it('opens a book with the results beside it, and goes back to them', async () => {
    fakeApi([aBook('dune', 'Dune'), aBook('messiah', 'Dune Messiah')]);
    const { router, user } = renderApp('/admin/catalogue/books?q=dune', en);

    await user.click(await screen.findByRole('link', { name: 'Dune' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Dune' })).toBeInTheDocument();
    expect(screen.getByRole('navigation', { name: 'Your list' })).toHaveTextContent('Dune Messiah');
    expect(document.title).toBe('Dune · Hexbound');

    router.history.back();
    await waitFor(() => {
      expect(screen.getByRole('link', { name: 'Dune' })).toHaveFocus();
    });
    expect(router.state.location.search).toEqual({ q: 'dune' });
  });
});

describe('a book in Admin mode', () => {
  it('sends only what was changed, an emptied field as nothing', async () => {
    const api = fakeApi([aBook('dune', 'Dune')]);
    const { user } = open('dune');

    await user.type(await field('Title'), ' (deluxe)');
    await user.clear(await field('Pages'));
    await user.type(await field('Hours'), '2');
    await save(user);

    expect(await screen.findByRole('heading', { level: 1, name: 'Dune (deluxe)' })).toBeInTheDocument();
    expect(await screen.findByText('Saved.')).toBeInTheDocument();
    // A provider's ISBN never goes, even unchanged.
    expect(api.sent).toEqual([{ title: 'Dune (deluxe)', page_count: null, duration_minutes: 120 }]);
  });

  it('sends nothing when nothing was changed', async () => {
    const api = fakeApi([aBook('dune', 'Dune')]);
    const { user } = open('dune');

    await field('Title');
    await save(user);

    expect(api.sent).toEqual([]);
  });

  it('shows the ISBN of a provider’s book, with no way to change it', async () => {
    fakeApi([aBook('dune', 'Dune')]);
    open('dune');

    expect(await screen.findByText('ISBN 9780441172719')).toBeInTheDocument();
    expect(screen.queryByRole('textbox', { name: 'ISBN' })).not.toBeInTheDocument();
    expect(screen.queryByText('Added by hand.')).not.toBeInTheDocument();
  });

  it('says under the field that another book has the ISBN, and keeps what was typed', async () => {
    fakeApi([byHand()], { takesIsbn: false });
    const { user } = open('zine');

    const isbn = await field('ISBN');
    await user.type(isbn, '978-0-441-17271-9');
    await save(user);

    expect(await screen.findByText('Another book already has this ISBN.')).toBeInTheDocument();
    expect(isbn).toHaveValue('978-0-441-17271-9');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('adds, reorders and removes Authors', async () => {
    const api = fakeApi([aBook('dune', 'Dune')]);
    const { user } = open('dune');

    const authors = await screen.findByRole('textbox', { name: 'Authors' });
    await user.type(authors, 'brian');
    await user.click(await screen.findByRole('button', { name: 'Brian Herbert' }));
    await user.type(authors, 'Kevin Anderson{Enter}');
    await user.click(screen.getByRole('button', { name: 'Move Brian Herbert up' }));
    await user.click(screen.getByRole('button', { name: 'Remove Frank Herbert' }));
    await save(user);

    await waitFor(() => {
      expect(api.sent).toEqual([{ authors: [{ id: 'brian' }, { name: 'Kevin Anderson' }] }]);
    });
  });

  it('keeps what is typed while the book is put in a Series', async () => {
    const api = fakeApi([aBook('dune', 'Dune')]);
    const { user } = open('dune');

    const title = await field('Title');
    await user.type(title, ' II');
    await user.click(screen.getByRole('button', { name: 'Add to a series' }));
    const dialog = await screen.findByRole('dialog');
    await user.type(within(dialog).getByRole('textbox', { name: 'Series' }), 'Dune saga');
    await user.type(within(dialog).getByRole('textbox', { name: 'Position' }), '1');
    await user.click(within(dialog).getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('link', { name: 'Dune saga' })).toHaveAttribute('href', '/admin/catalogue/series/dune');
    expect(api.places).toEqual([{ position: 1 }]);
    expect(title).toHaveValue('Dune II');
    expect(api.sent).toEqual([]);
  });

  it('asks before something typed is left behind', async () => {
    fakeApi([aBook('dune', 'Dune')]);
    const { router, user } = open('dune');

    await user.type(await field('Title'), ' II');
    await user.click(screen.getByRole('link', { name: 'Frank Herbert' }));

    expect(await screen.findByRole('alertdialog')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/catalogue/books/dune');
  });

  it('shows "not found" for a book that does not exist', async () => {
    fakeApi([]);
    open('gone');

    expect(await screen.findByText('Page not found')).toBeInTheDocument();
  });
});
