import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getGetSeriesUrl, getRenameSeriesUrl } from '@shelf/contract';
import type { SeriesName, SeriesPage } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const id = 'patternist';
const seriesUrl = apiUrl(getGetSeriesUrl(id));
const renameUrl = apiUrl(getRenameSeriesUrl(id));

const anEdition = (title: string, language: string | null) => ({
  ...anItem(title, { author: 'Octavia Butler' }).edition,
  language,
});

/** Tome 1 in two languages, tome 2 as printed, and one without a position or a language. */
function aSeries() {
  return {
    id,
    name: 'Patternist',
    rows: [
      {
        position: 1,
        editions: [
          { edition: anEdition('Wild Seed', 'eng'), in_my_library: false },
          { edition: anEdition('La Semence', 'fre'), in_my_library: false },
        ],
      },
      { position: 2, editions: [{ edition: anEdition('Mind of My Mind', 'eng'), label: 'II', in_my_library: false }] },
      { editions: [{ edition: anEdition('Survivor', null), in_my_library: false }] },
    ],
  } satisfies SeriesPage;
}

/** `GET /series/{id}` answers with what is held, and a rename changes it. */
function fakeSeries(series: SeriesPage = aSeries()) {
  const held = { series, renames: [] as SeriesName[] };
  server.use(
    http.get(seriesUrl, () => HttpResponse.json(held.series)),
    http.patch(renameUrl, async ({ request }) => {
      const body = (await request.json()) as SeriesName;
      held.renames.push(body);
      held.series = { ...held.series, name: body.name };
      return HttpResponse.json({ id, name: body.name });
    }),
  );
  return held;
}

const titles = () =>
  within(screen.getByRole('list', { name: 'Books in the series' }))
    .getAllByRole('heading', { level: 2 })
    .map((heading) => heading.textContent);

describe('A Series', () => {
  it('lists its books in order, by tome, with what tells them apart', async () => {
    fakeLibrary();
    fakeSeries();
    renderApp(`/series/${id}`, en);

    expect(await screen.findByRole('heading', { level: 1, name: 'Patternist' })).toBeVisible();
    expect(titles()).toEqual(['Wild Seed', 'La Semence', 'Mind of My Mind', 'Survivor']);
    expect(screen.getByText('Position 1')).toBeInTheDocument();
    expect(screen.getByText('Position II')).toBeInTheDocument();
    expect(screen.getByText('No position')).toBeInTheDocument();
    expect(screen.getByText('French · Print')).toBeVisible();
  });

  it('filters by language from the address', async () => {
    fakeLibrary();
    fakeSeries();
    const { user, router } = renderApp(`/series/${id}?language=fre`, en);

    await screen.findByRole('heading', { name: 'La Semence' });
    expect(titles()).toEqual(['La Semence']);

    await user.click(screen.getByRole('button', { name: 'Language French' }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'All' }));

    await waitFor(() => {
      expect(titles()).toHaveLength(4);
    });
    expect(router.state.location.search).toEqual({});
  });

  it('offers no language filter for a single language, and ignores one in the address', async () => {
    fakeLibrary();
    const series = aSeries();
    fakeSeries({ ...series, rows: series.rows.slice(1) });
    renderApp(`/series/${id}?language=fre`, en);

    await screen.findByRole('heading', { name: 'Survivor' });
    expect(titles()).toEqual(['Mind of My Mind', 'Survivor']);
    expect(screen.queryByRole('button', { name: /^Language/ })).not.toBeInTheDocument();
  });

  it('is renamed with Save, and focus goes back to Rename', async () => {
    fakeLibrary();
    const held = fakeSeries();
    const { user } = renderApp(`/series/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Rename' }));
    const field = screen.getByRole('textbox', { name: 'Series name' });
    await user.clear(field);
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Write a name.');

    await user.type(field, ' Patternmaster ');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('heading', { level: 1, name: 'Patternmaster' })).toBeVisible();
    expect(held.renames).toEqual([{ name: 'Patternmaster' }]);
    expect(screen.getByRole('button', { name: 'Rename' })).toHaveFocus();
  });

  it('keeps what was typed when the rename is refused, and asks before leaving', async () => {
    fakeLibrary();
    fakeSeries();
    server.use(http.patch(renameUrl, () => problemResponse(aProblem(422, 'validation'))));
    const { user, router } = renderApp(`/series/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Rename' }));
    await user.type(screen.getByRole('textbox', { name: 'Series name' }), ' series');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    expect(screen.getByRole('textbox', { name: 'Series name' })).toHaveValue('Patternist series');

    await user.click(screen.getByRole('link', { name: 'Wild Seed' }));

    expect(await screen.findByRole('alertdialog')).toBeVisible();
    expect(router.state.location.pathname).toBe(`/series/${id}`);
  });

  it('keeps the name as the document title, while renaming too', async () => {
    fakeLibrary();
    fakeSeries();
    const { user } = renderApp(`/series/${id}`, en);

    await user.click(await screen.findByRole('button', { name: 'Rename' }));

    expect(document.title).toContain('Patternist');
  });

  it('says there is no book yet', async () => {
    fakeLibrary();
    fakeSeries({ id, name: 'Patternist', rows: [] });
    renderApp(`/series/${id}`, en);

    expect(await screen.findByText('No book here yet.')).toBeVisible();
  });
});
