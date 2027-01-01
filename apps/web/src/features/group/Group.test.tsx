import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getListLibrariesUrl, getListReadingNowUrl, getSearchOwnedEditionsUrl } from '@shelf/contract';
import type { OwnedEditions, PersonReading } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { aLibrary, graceId } from '@/test/member-library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const ownId = '01936f7e-0000-7000-8000-000000000009';

const libraries = [aLibrary('Ada', { id: ownId, is_own: true }), aLibrary('Zoé', { id: 'z' }), aLibrary('Grace'), aLibrary(null, { id: 'n' })];
const librariesHandler = (list = libraries) => http.get(apiUrl(getListLibrariesUrl()), () => HttpResponse.json(list));
const readingHandler = (people: PersonReading[]) => http.get(apiUrl(getListReadingNowUrl()), () => HttpResponse.json(people));

const refused = () => problemResponse(aProblem(422, 'validation'));
const readingUrl = apiUrl(getListReadingNowUrl());
const refusedReadingHandler = http.get(readingUrl, refused);

const askedText = (request: Request) => String(new URL(request.url).searchParams.get('q'));

function searchHandler(found: (text: string) => OwnedEditions) {
  // The handler matches whatever is asked after the path.
  const url = new URL(apiUrl(getSearchOwnedEditionsUrl({ q: '' })));
  return http.get(url.origin + url.pathname, ({ request }) => HttpResponse.json(found(askedText(request))));
}

const names = () => screen.getAllByRole('listitem').map((item) => item.textContent);

describe('Circle', () => {
  it('lists the other members with a name, in alphabetical order', async () => {
    fakeLibrary();
    server.use(librariesHandler());
    renderApp('/circle', en);

    expect(await screen.findByRole('link', { name: 'Grace' })).toHaveAttribute('href', `/libraries/${graceId}`);
    expect(names().filter((name) => ['Ada', 'Grace', 'Zoé'].includes(name))).toEqual(['Grace', 'Zoé']);
    expect(screen.queryByRole('heading', { name: 'Reading now' })).not.toBeInTheDocument();
  });

  it('says there is no other member yet', async () => {
    fakeLibrary();
    server.use(librariesHandler([aLibrary('Ada', { id: ownId, is_own: true })]));
    renderApp('/circle', en);

    expect(await screen.findByText('Nobody else in your circle yet.')).toBeVisible();
  });

  it('shows what others read, with your mark, and the book opens with their copy', async () => {
    const mine = anItem('Piranesi');
    fakeLibrary(mine);
    server.use(
      librariesHandler(),
      readingHandler([
        {
          library_id: graceId,
          user: { id: 'grace', display_name: 'Grace' },
          books: [{ item_id: 'g1', edition: mine.edition, progress: { position: 90, unit: 'page', percent: 30 } }],
        },
      ]),
    );
    renderApp('/circle', en);

    const book = await screen.findByRole('link', { name: 'Piranesi' });
    expect(book).toHaveAttribute('href', `/books/${mine.edition.id}?with=${graceId}`);
    expect(screen.getByText('30%')).toBeVisible();
    expect(await screen.findByText('You have it')).toBeVisible();
  });

  it('answers who has a book in place of the rest, and keeps the text in the address', async () => {
    const found = anItem('Kindred', { author: 'Octavia Butler' });
    fakeLibrary();
    server.use(
      librariesHandler(),
      searchHandler((text) => ({
        more: false,
        editions:
          text === 'kin'
            ? [
                {
                  edition: found.edition,
                  owners: [
                    { item_id: 'a', lent: false, library_id: ownId, user: { id: 'ada', display_name: 'Ada' } },
                    { item_id: 'g', lent: true, library_id: graceId, user: { id: 'grace', display_name: 'Grace' } },
                  ],
                },
              ]
            : [],
      })),
    );
    const { user, router } = renderApp('/circle', en);

    await user.type(await screen.findByRole('searchbox', { name: /Does anyone have this/ }), 'kin');

    const owners = await screen.findByRole('list', { name: 'Who has Kindred' });
    expect(within(owners).getByRole('link', { name: 'You' })).toHaveAttribute('href', `/books/${found.edition.id}?with=${ownId}`);
    expect(within(owners).getByRole('link', { name: 'Grace' })).toBeVisible();
    expect(owners).toHaveTextContent('lent');
    expect(screen.queryByRole('heading', { name: 'Members' })).not.toBeInTheDocument();
    expect(router.state.location.search).toEqual({ q: 'kin' });
  });

  it('says nobody has the book, and clears the search', async () => {
    fakeLibrary();
    server.use(
      librariesHandler(),
      searchHandler(() => ({ editions: [], more: false })),
    );
    const { user, router } = renderApp('/circle?q=nothing', en);

    expect(await screen.findByText('Nobody in your circle has that book.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Clear search' }));

    expect(await screen.findByRole('heading', { name: 'Members' })).toBeVisible();
    await waitFor(() => {
      expect(router.state.location.search).toEqual({});
    });
  });

  it('keeps the members when what is being read cannot be loaded', async () => {
    fakeLibrary();
    server.use(librariesHandler(), refusedReadingHandler);
    renderApp('/circle', en);

    expect(await screen.findByRole('link', { name: 'Grace' })).toBeVisible();
    expect(await screen.findByRole('button', { name: /again/i })).toBeVisible();
  });
});
