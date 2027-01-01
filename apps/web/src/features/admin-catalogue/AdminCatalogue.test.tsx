import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getDeleteAuthorUrl,
  getDeleteSeriesUrl,
  getGetAuthorUrl,
  getGetSeriesUrl,
  getListLookalikeAuthorsUrl,
  getListLookalikeSeriesUrl,
  getMergeAuthorUrl,
  getMergeSeriesUrl,
  getRenameAuthorUrl,
  getRenameSeriesUrl,
  getSearchAuthorsUrl,
  getSearchSeriesUrl,
} from '@shelf/contract';
import type { Edition } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { anItem } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const urlLookalikes = apiUrl(getListLookalikeAuthorsUrl());

const anEdition = (id: string, title: string): Edition => ({ ...anItem(title).edition, id });
const dune = anEdition('dune', 'Dune');
const emma = anEdition('emma', 'Emma');
const ubik = anEdition('ubik', 'Ubik');

interface Held {
  id: string;
  name: string;
  editions: Edition[];
}

const notFound = () => problemResponse(aProblem(404, 'not_found'));

/** An API holding Authors or Series, and what was sent to it. */
function fakeApi(kind: 'authors' | 'series', entries: Held[], { refusesDelete = false, refusesChanges = false } = {}) {
  const held = { entries, sent: [] as unknown[], searched: [] as string[] };
  const isAuthors = kind === 'authors';
  const find = (id: unknown) => held.entries.find((entry) => entry.id === id);
  const pageOf = (entry: Held) =>
    isAuthors
      ? entry
      : {
          id: entry.id,
          name: entry.name,
          rows: entry.editions.map((edition, at) => ({ position: at + 1, editions: [{ edition, in_my_library: false }] })),
        };
  const searchUrl = apiUrl((isAuthors ? getSearchAuthorsUrl : getSearchSeriesUrl)({ q: '' }).replace(/\?.*/, ''));
  const listLookalikes = isAuthors ? getListLookalikeAuthorsUrl : getListLookalikeSeriesUrl;
  const lookalikesUrl = apiUrl(listLookalikes());
  const oneUrl = apiUrl((isAuthors ? getGetAuthorUrl : getGetSeriesUrl)(':id'));
  const renameUrl = apiUrl((isAuthors ? getRenameAuthorUrl : getRenameSeriesUrl)(':id'));
  const removalUrl = apiUrl((isAuthors ? getDeleteAuthorUrl : getDeleteSeriesUrl)(':id'));
  const mergeUrl = apiUrl((isAuthors ? getMergeAuthorUrl : getMergeSeriesUrl)(':id'));

  server.use(
    meHandler(aMe({ language: 'en', role: 'admin' })),
    http.get(lookalikesUrl, () => HttpResponse.json([])),
    http.get(searchUrl, ({ request }) => {
      const q = new URL(request.url).searchParams.get('q') ?? '';
      held.searched.push(q);
      const found = held.entries.filter((entry) => entry.name.toLowerCase().includes(q.toLowerCase()));
      return HttpResponse.json(found.slice(0, 20).map(({ id, name, editions }) => ({ id, name, books: editions.length })));
    }),
    http.get(oneUrl, ({ params: { id } }) => {
      const entry = find(id);
      return entry ? HttpResponse.json(pageOf(entry)) : notFound();
    }),
    http.patch(renameUrl, async ({ request, params: { id } }) => {
      const { name } = (await request.json()) as { name: string };
      held.sent.push({ rename: name });
      if (refusesChanges) return problemResponse(aProblem(500, 'internal'));
      const entry = find(id);
      if (!entry) return notFound();
      entry.name = name;
      return HttpResponse.json({ id: entry.id, name });
    }),
    http.delete(removalUrl, ({ params: { id } }) => {
      held.sent.push({ delete: id });
      if (refusesDelete) {
        const entry = find(id);
        if (entry) entry.editions = [dune];
        return problemResponse(aProblem(409, 'author_listed'));
      }
      held.entries = held.entries.filter((entry) => entry.id !== id);
      return new HttpResponse(null, { status: 204 });
    }),
    http.post(mergeUrl, async ({ request, params: { id } }) => {
      const { into } = (await request.json()) as { into: string };
      held.sent.push({ merge: id, into });
      if (refusesChanges) return problemResponse(aProblem(500, 'internal'));
      const source = find(id);
      const target = find(into);
      if (!source || !target) return notFound();
      target.editions = [...target.editions, ...source.editions.filter((edition) => !target.editions.includes(edition))];
      held.entries = held.entries.filter((entry) => entry !== source);
      return HttpResponse.json({ id: target.id, name: target.name });
    }),
  );
  return held;
}

const herbert = () => ({ id: 'herbert', name: 'F. Herbert', editions: [dune, emma] });
const frank = () => ({ id: 'frank', name: 'Frank Herbert', editions: [dune, ubik] });
const nobody = () => ({ id: 'nobody', name: 'Nobody', editions: [] });

const survivor = () => screen.findByRole('heading', { level: 1, name: 'Frank Herbert' });
const press = async (user: ReturnType<typeof renderApp>['user'], name: string) => {
  await user.click(await screen.findByRole('button', { name }));
};

describe('Admin Authors and Series searches', () => {
  it('lists the likely duplicates until a name is typed', async () => {
    fakeApi('authors', [herbert(), frank()]);
    server.use(
      http.get(urlLookalikes, () =>
        HttpResponse.json([
          [
            { id: 'herbert', name: 'F. Herbert', books: 1 },
            { id: 'frank', name: 'F.Herbert', books: 3 },
          ],
        ]),
      ),
    );
    const { user } = renderApp('/admin/catalogue/authors', en);

    const duplicates = await screen.findByRole('region', { name: 'Possible duplicates' });
    expect(within(duplicates).getByRole('link', { name: 'F.Herbert' })).toBeVisible();
    expect(within(duplicates).getByText('3 books')).toBeVisible();

    await user.type(screen.getByRole('searchbox', { name: 'Search authors' }), 'herb');
    expect(screen.queryByRole('region', { name: 'Possible duplicates' })).not.toBeInTheDocument();
  });

  it('asks nothing until a name is typed, keeps it in the address and finds the Authors', async () => {
    const api = fakeApi('authors', [herbert(), frank()]);
    const { router, user } = renderApp('/admin/catalogue/authors', en);

    const search = await screen.findByRole('searchbox', { name: 'Search authors' });
    expect(api.searched).toEqual([]);

    await user.type(search, 'herb');
    await user.click(await screen.findByRole('link', { name: 'Frank Herbert' }));
    expect(await survivor()).toBeInTheDocument();

    router.history.back();
    expect(await screen.findByRole('searchbox', { name: 'Search authors' })).toHaveValue('herb');
    expect(router.state.location.search).toEqual({ q: 'herb' });
    await waitFor(() => {
      expect(screen.getByRole('link', { name: 'Frank Herbert' })).toHaveFocus();
    });
  });

  it('says when no Series has that name', async () => {
    fakeApi('series', []);
    renderApp('/admin/catalogue/series?q=nothing', en);

    expect(await screen.findByText('No series by that name.')).toBeInTheDocument();
  });

  it('asks for more letters when as many match as the API answers', async () => {
    fakeApi(
      'series',
      Array.from({ length: 21 }, (_, at) => ({ id: `s${at}`, name: `Saga ${at}`, editions: [] })),
    );
    renderApp('/admin/catalogue/series?q=saga', en);

    expect(await screen.findByText('Type more letters to narrow the list.')).toBeInTheDocument();
    expect(screen.getAllByRole('link', { name: /^Saga/ })).toHaveLength(20);
  });
});

describe('an Author in Admin mode', () => {
  it('lists their books, each leading to its Admin page with the list beside it', async () => {
    fakeApi('authors', [herbert()]);
    const { router, user } = renderApp('/admin/catalogue/authors/herbert', en);

    await user.click(await screen.findByRole('link', { name: 'Emma' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/catalogue/books/emma');
    });
    // The address changes before the page is drawn.
    expect(await screen.findByRole('navigation', { name: 'Your list' })).toHaveTextContent('Dune');
  });

  it('renames them', async () => {
    const api = fakeApi('authors', [herbert()]);
    const { user } = renderApp('/admin/catalogue/authors/herbert', en);

    const field = await screen.findByRole('textbox', { name: 'Name' });
    await user.clear(field);
    await press(user, 'Save');
    expect(screen.getByRole('alert')).toHaveTextContent('Write a name.');

    await user.type(field, 'Frank Herbert{Enter}');

    expect(await survivor()).toBeInTheDocument();
    expect(field).toHaveValue('Frank Herbert');
    expect(api.sent).toEqual([{ rename: 'Frank Herbert' }]);
  });

  it('asks before an unsaved name is left behind', async () => {
    fakeApi('authors', [herbert()]);
    const { router, user } = renderApp('/admin/catalogue/authors/herbert', en);

    await user.type(await screen.findByRole('textbox', { name: 'Name' }), ' Jr');
    await user.click(screen.getByRole('link', { name: 'Dune' }));

    expect(await screen.findByRole('alertdialog')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/catalogue/authors/herbert');
  });

  it('merges them into another, showing its books and what moves first', async () => {
    const api = fakeApi('authors', [herbert(), frank()]);
    const { router, user } = renderApp('/admin/catalogue/authors/herbert', en);

    // An unsaved name goes with the Author: it asks nothing.
    await user.type(await screen.findByRole('textbox', { name: 'Name' }), ' Jr');
    await press(user, 'Merge into…');
    await user.type(screen.getByRole('searchbox', { name: 'Search for the author who stays' }), 'herbert');
    const match = await screen.findByRole('button', { name: 'Frank Herbert' });
    expect(screen.queryByRole('button', { name: 'F. Herbert' })).not.toBeInTheDocument();
    await user.click(match);
    expect(await screen.findByRole('heading', { name: 'Ubik' })).toBeInTheDocument();
    await press(user, 'Merge');

    const dialog = await screen.findByRole('alertdialog', { name: 'Merge F. Herbert into Frank Herbert?' });
    expect(dialog).toHaveTextContent('F. Herbert disappears and Frank Herbert stays. 1 book moves. 1 book already lists Frank Herbert');
    await user.click(within(dialog).getByRole('button', { name: 'Merge' }));

    expect(await survivor()).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/catalogue/authors/frank');
    expect(await screen.findByRole('link', { name: 'Emma' })).toBeInTheDocument();
    expect(api.sent).toEqual([{ merge: 'herbert', into: 'frank' }]);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it('keeps what was typed and chosen when a change is refused', async () => {
    fakeApi('authors', [herbert(), frank()], { refusesChanges: true });
    const { user } = renderApp('/admin/catalogue/authors/herbert', en);

    const field = await screen.findByRole('textbox', { name: 'Name' });
    await user.type(field, ' Jr{Enter}');
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(field).toHaveValue('F. Herbert Jr');

    await press(user, 'Merge into…');
    await user.type(screen.getByRole('searchbox'), 'frank');
    await press(user, 'Frank Herbert');
    await press(user, 'Merge');
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Merge' }));

    expect(await screen.findAllByRole('alert')).not.toHaveLength(0);
    expect(screen.getByRole('heading', { level: 3, name: 'Frank Herbert' })).toBeInTheDocument();
  });

  it('leaves the focus in the name field once a merge target is chosen', async () => {
    fakeApi('authors', [herbert(), frank()]);
    const { user } = renderApp('/admin/catalogue/authors/herbert', en);

    await press(user, 'Merge into…');
    await user.type(screen.getByRole('searchbox'), 'frank');
    await press(user, 'Frank Herbert');
    await screen.findByRole('heading', { level: 3, name: 'Frank Herbert' });
    const field = screen.getByRole('textbox', { name: 'Name' });
    await user.type(field, ' Jr');

    expect(field).toHaveValue('F. Herbert Jr');
    expect(field).toHaveFocus();
  });

  it('can still leave a merge whose target cannot be read', async () => {
    const api = fakeApi('authors', [herbert(), frank()]);
    const { user } = renderApp('/admin/catalogue/authors/herbert', en);

    await press(user, 'Merge into…');
    await user.type(screen.getByRole('searchbox'), 'frank');
    const match = await screen.findByRole('button', { name: 'Frank Herbert' });
    api.entries = api.entries.filter((entry) => entry.id !== 'frank');
    await user.click(match);
    expect(await screen.findByText('Page not found')).toBeInTheDocument();
    await press(user, 'Choose another');

    expect(screen.getByRole('searchbox')).toBeInTheDocument();
  });

  it('offers no deletion while a book lists them', async () => {
    fakeApi('authors', [herbert()]);
    renderApp('/admin/catalogue/authors/herbert', en);

    expect(await screen.findByText(/Merge them instead/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Delete' })).not.toBeInTheDocument();
  });

  it('deletes one no book lists, after asking, and goes back to the search', async () => {
    const api = fakeApi('authors', [nobody()]);
    const { router, user } = renderApp('/admin/catalogue/authors/nobody', en);

    await press(user, 'Delete');
    await user.click(await screen.findByRole('button', { name: 'Delete them' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/catalogue/authors');
    });
    expect(api.sent).toEqual([{ delete: 'nobody' }]);
  });

  it('says why a deletion was refused, and shows the book that keeps them', async () => {
    fakeApi('authors', [nobody()], { refusesDelete: true });
    const { user } = renderApp('/admin/catalogue/authors/nobody', en);

    await press(user, 'Delete');
    await user.click(await screen.findByRole('button', { name: 'Delete them' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('A book still lists this author.');
    expect(await screen.findByRole('link', { name: 'Dune' })).toBeInTheDocument();
  });

  it('shows "not found" for one that is gone', async () => {
    fakeApi('authors', []);
    renderApp('/admin/catalogue/authors/gone', en);

    expect(await screen.findByText('Page not found')).toBeInTheDocument();
  });
});

describe('a Series in Admin mode', () => {
  it('says when it has no book', async () => {
    fakeApi('series', [nobody()]);
    renderApp('/admin/catalogue/series/nobody', en);

    expect(await screen.findByText('No book here yet.')).toBeInTheDocument();
  });

  it('merges it into another', async () => {
    const api = fakeApi('series', [herbert(), frank()]);
    const { router, user } = renderApp('/admin/catalogue/series/herbert', en);

    await press(user, 'Merge into…');
    await user.type(screen.getByRole('searchbox', { name: 'Search for the series that stays' }), 'frank');
    await press(user, 'Frank Herbert');
    await press(user, 'Merge');
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent('1 book moves. 1 book is already in Frank Herbert and keeps its position there.');
    await user.click(within(dialog).getByRole('button', { name: 'Merge' }));

    expect(await survivor()).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/catalogue/series/frank');
    expect(api.sent).toEqual([{ merge: 'herbert', into: 'frank' }]);
  });

  it('deletes it, after asking', async () => {
    const api = fakeApi('series', [herbert()]);
    const { router, user } = renderApp('/admin/catalogue/series/herbert', en);

    await press(user, 'Delete');
    expect(await screen.findByRole('alertdialog')).toHaveTextContent('Its books stay but lose their place in it.');
    await press(user, 'Delete it');

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/catalogue/series');
    });
    expect(api.sent).toEqual([{ delete: 'herbert' }]);
  });
});
