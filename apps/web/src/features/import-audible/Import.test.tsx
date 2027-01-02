import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddLibraryItemUrl,
  getCreateReadingUrl,
  getFindEditionCoverUrl,
  getGetEditionByAsinUrl,
  getListReadingsUrl,
  getPutEditionByAsinUrl,
  getSearchEditionsUrl,
  getUpdateLibraryItemUrl,
} from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { aHistoryCsv, aLibraryCsv, aZip, listened } from '@/test/audible';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const BOOKS: Record<string, string>[] = [
  { ASIN: 'B000000001', Title: 'The Salt Lantern', 'Is Finished': 'Yes', 'Book Series Info': 'asin:B1,title:Tides', Subtitle: 'Book 2' },
  { ASIN: 'B000000002', Title: 'Borrowed Time', 'Acquisition Method': 'Not Available' },
];
const HISTORY = [listened('B000000001', '2025-01-05', 0, 100)];
const urlSearch = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
const urlByAsin = apiUrl(getGetEditionByAsinUrl(':asin'));
const urlPutByAsin = apiUrl(getPutEditionByAsinUrl(':asin'));
const urlAddItem = apiUrl(getAddLibraryItemUrl());
const urlUpdateItem = apiUrl(getUpdateLibraryItemUrl(':id'));
const urlListReadings = apiUrl(getListReadingsUrl(':id'));
const urlAddReading = apiUrl(getCreateReadingUrl(':id'));
const urlFindCover = apiUrl(getFindEditionCoverUrl(':id'));

async function anExport() {
  const files = { 'x/Library.csv': aLibraryCsv(BOOKS), 'x/Listening History.csv': aHistoryCsv(HISTORY) };
  const zip = await aZip(files);
  return new File([zip], 'Audible.zip');
}

/** A catalogue with neither book, recording what is written. */
function emptyCatalogue() {
  const sent: unknown[] = [];
  const searched: unknown[] = [];
  const item = anItem('The Salt Lantern', { format: 'audio' });
  server.use(
    http.post(urlFindCover, ({ params }) => {
      searched.push(params['id']);
      return HttpResponse.json({ ...item.edition, cover_url: 'https://covers.example/1.jpg' });
    }),
    http.get(urlByAsin, () => problemResponse(aProblem(404, 'not_found'))),
    http.get(urlSearch, () => HttpResponse.json({ editions: [], more: false })),
    http.put(urlPutByAsin, async ({ params, request }) => {
      sent.push([params['asin'], await request.json()]);
      return HttpResponse.json(item.edition, { status: 201 });
    }),
    http.post(urlAddItem, async ({ request }) => {
      sent.push(await request.json());
      return HttpResponse.json(item, { status: 201 });
    }),
    http.post(urlAddReading, async ({ request }) => {
      sent.push(await request.json());
      return HttpResponse.json({ id: 'r', library_item_id: item.id, created_at: item.created_at }, { status: 201 });
    }),
  );
  return { sent, item, searched };
}

describe('importing from Audible', () => {
  it('shows the books for review, then adds those ticked with their Series and dates', async () => {
    fakeLibrary();
    const { sent, item, searched } = emptyCatalogue();
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await user.upload(await screen.findByLabelText('Your Audible file'), await anExport());

    await checked();
    expect(screen.getByRole('checkbox', { name: 'The Salt Lantern' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Borrowed Time' })).not.toBeChecked();
    expect(screen.getByText(/^Read from .* to .*2025$/)).toBeVisible();
    expect(screen.getByRole('textbox', { name: 'Number of The Salt Lantern in Tides' })).toHaveValue('2');

    await user.click(screen.getByRole('button', { name: 'Add 1 book' }));

    expect(await screen.findByText('1 book added to your library.')).toBeVisible();
    expect(await screen.findByText('Found 1 cover.')).toBeVisible();
    expect(searched).toEqual([item.edition.id]);
    expect(sent).toEqual([
      ['B000000001', expect.objectContaining({ title: 'The Salt Lantern', series: [{ name: 'Tides', position: '2' }] })],
      { edition_id: item.edition.id, ownership: 'owned' },
      { started_on: '2025-01-05', finished_on: '2025-01-05', outcome: 'finished' },
    ]);
  });

  it('says so when the file is not an Audible export', async () => {
    fakeLibrary();
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await user.upload(await screen.findByLabelText('Your Audible file'), new File(['nope'], 'other.zip'));

    expect(await screen.findByRole('alert')).toHaveTextContent('That isn’t the file Amazon sends for Audible.');
  });
});

/** Hexbound already has an audio Edition looking like the first book, with no ASIN. */
function lookalike(item: ReturnType<typeof anItem>) {
  server.use(http.get(urlSearch, () => HttpResponse.json({ editions: [item.edition], more: false })));
}

async function upload(user: ReturnType<typeof renderApp>['user']) {
  await user.upload(await screen.findByLabelText('Your Audible file'), await anExport());
  await checked();
}

/** Every book of the file has been looked up. */
async function checked() {
  await screen.findByRole('button', { name: /^Add \d+ books?$/ });
  await waitFor(() => {
    expect(screen.queryByText(/^Checking/)).not.toBeInTheDocument();
  });
}

const add = () => screen.getByRole('button', { name: 'Add 1 book' });
const aSuggestion = () => anItem('The Salt Lantern', { format: 'audio', author: 'Mira Vale' });

describe('importing what Hexbound or your Library already has', () => {
  it.each([
    ['accepted', true],
    ['declined', false],
  ])('names the Edition suggested only while it is %s', async (_, isAccepted) => {
    fakeLibrary();
    const { sent } = emptyCatalogue();
    const suggestion = aSuggestion();
    lookalike(suggestion);
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    await upload(user);

    if (!isAccepted) await user.click(screen.getByRole('checkbox', { name: /^Same recording as/ }));
    await user.click(add());
    await screen.findByText('1 book added to your library.');

    const [, body] = sent[0] as [string, { edition_id?: string }];
    expect(body.edition_id).toBe(isAccepted ? suggestion.edition.id : undefined);
  });

  it('leaves a book on loan as it is, and says so', async () => {
    const { item, sent } = emptyCatalogue();
    const held = { ...item, ownership: 'borrowed' as const };
    fakeLibrary(held);
    server.use(
      http.get(urlByAsin, () => HttpResponse.json(held.edition)),
      http.put(urlPutByAsin, () => HttpResponse.json(held.edition)),
      http.patch(urlUpdateItem, () => problemResponse(aProblem(409, 'loan_open'))),
    );
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    await upload(user);

    await user.click(add());

    expect(await screen.findByText('Left as it was, because it is on loan:')).toBeVisible();
    expect(screen.queryByText('Not added:')).not.toBeInTheDocument();
    // No Reading was added to it.
    expect(sent).toEqual([]);
  });

  it('has nothing to add for a book already owned and read', async () => {
    const { item, sent } = emptyCatalogue();
    fakeLibrary({ ...item, reading_status: 'finished' });
    server.use(http.get(urlByAsin, () => HttpResponse.json(item.edition)));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await upload(user);

    expect(screen.getByText('Already in your library (2)')).toBeVisible();
    expect(screen.queryByRole('checkbox', { name: 'The Salt Lantern' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Add 0 books' })).toBeDisabled();
    expect(sent).toEqual([]);
  });

  it('offers to look for the covers still missing when the file is read again', async () => {
    const { item, searched } = emptyCatalogue();
    const edition = { ...item.edition, source: 'audible' as const };
    fakeLibrary({ ...item, edition, reading_status: 'finished' });
    server.use(http.get(urlByAsin, () => HttpResponse.json(edition)));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await upload(user);
    await user.click(screen.getByRole('button', { name: 'Look for 2 missing covers' }));

    expect(await screen.findByText('Found 2 covers.')).toBeVisible();
    expect(searched).toHaveLength(2);
  });

  it('adds only the listen that is missing', async () => {
    const { item, sent } = emptyCatalogue();
    const finished = { ...item, reading_status: 'finished' as const };
    fakeLibrary(finished);
    server.use(
      http.get(urlByAsin, () => HttpResponse.json(item.edition)),
      http.put(urlPutByAsin, () => HttpResponse.json(item.edition)),
      http.get(urlListReadings, () =>
        HttpResponse.json([{ id: 'r', library_item_id: item.id, created_at: item.created_at, started_on: '2025-01-05', finished_on: '2025-01-05' }]),
      ),
    );
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    const twice = [...HISTORY, listened('B000000001', '2026-02-01', 0, 100)];
    const zip = await aZip({ 'x/Library.csv': aLibraryCsv(BOOKS), 'x/Listening History.csv': aHistoryCsv(twice) });
    await user.upload(await screen.findByLabelText('Your Audible file'), new File([zip], 'Audible.zip'));
    await checked();

    await user.click(add());

    expect(await screen.findByText('Marked 1 book you already had as read.')).toBeVisible();
    expect(sent).toEqual([{ started_on: '2026-02-01', finished_on: '2026-02-01', outcome: 'finished' }]);
  });
});

/** An export with the first book listened through twice. */
async function uploadTwiceHeard(user: ReturnType<typeof renderApp>['user']) {
  const twice = [...HISTORY, listened('B000000001', '2026-02-01', 0, 100)];
  const zip = await aZip({ 'x/Library.csv': aLibraryCsv(BOOKS), 'x/Listening History.csv': aHistoryCsv(twice) });
  await user.upload(await screen.findByLabelText('Your Audible file'), new File([zip], 'Audible.zip'));
  await checked();
}

/** Owned and finished once, on the day of the first listen. */
function readOnce(item: ReturnType<typeof anItem>) {
  server.use(
    http.get(urlListReadings, () =>
      HttpResponse.json([{ id: 'r', library_item_id: item.id, created_at: item.created_at, started_on: '2025-01-05', finished_on: '2025-01-05' }]),
    ),
  );
}

describe('the dates of a book you have already read', () => {
  const dropDates = { name: 'Remove the dates of The Salt Lantern' };

  it('cannot be taken off, as a listen with none could not be told from the one recorded', async () => {
    const { item } = emptyCatalogue();
    fakeLibrary({ ...item, reading_status: 'finished' });
    readOnce(item);
    server.use(http.get(urlByAsin, () => HttpResponse.json(item.edition)));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await uploadTwiceHeard(user);

    expect(screen.getByRole('checkbox', { name: 'The Salt Lantern' })).toBeChecked();
    expect(screen.queryByRole('button', dropDates)).not.toBeInTheDocument();
  });

  it('come back when the recording suggested is accepted again', async () => {
    const { item, sent } = emptyCatalogue();
    const { edition } = aSuggestion();
    const held = { ...item, edition, reading_status: 'finished' as const };
    fakeLibrary(held);
    readOnce(held);
    lookalike(held);
    server.use(http.put(urlPutByAsin, () => HttpResponse.json(edition)));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    await uploadTwiceHeard(user);
    const same = screen.getByRole('checkbox', { name: /^Same recording as/ });

    await user.click(same);
    await user.click(screen.getByRole('button', dropDates));
    await user.click(same);
    expect(screen.queryByText('Finished, date unknown')).not.toBeInTheDocument();
    await user.click(add());

    // Its cover search is let finish, so that no request of it reaches the next test.
    expect(await screen.findByText('Found 1 cover.')).toBeVisible();
    expect(await screen.findByText('Marked 1 book you already had as read.')).toBeVisible();
    expect(sent).toEqual([{ started_on: '2026-02-01', finished_on: '2026-02-01', outcome: 'finished' }]);
  });
});

describe('a search for covers that is still running', () => {
  it('takes in the covers of the books added meanwhile, one at a time', async () => {
    const { item } = emptyCatalogue();
    const edition = { ...item.edition, source: 'audible' as const };
    const other = { ...anItem('Borrowed Time', { format: 'audio' }).edition, source: 'audible' as const };
    fakeLibrary({ ...item, edition, reading_status: 'finished' });
    const searched: unknown[] = [];
    let running = 0;
    let most = 0;
    const held = Promise.withResolvers<undefined>();
    server.use(
      http.get(urlByAsin, ({ params }) =>
        params['asin'] === 'B000000001' ? HttpResponse.json(edition) : problemResponse(aProblem(404, 'not_found')),
      ),
      http.put(urlPutByAsin, () => HttpResponse.json(other, { status: 201 })),
      http.post(urlFindCover, async ({ params }) => {
        searched.push(params['id']);
        running += 1;
        most = Math.max(most, running);
        await held.promise;
        running -= 1;
        return HttpResponse.json({ ...edition, cover_url: 'https://covers.example/1.jpg' });
      }),
    );
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    await upload(user);
    await user.click(screen.getByRole('button', { name: 'Look for 1 missing cover' }));
    await waitFor(() => {
      expect(searched).toEqual([edition.id]);
    });

    await user.click(screen.getByRole('checkbox', { name: 'Borrowed Time' }));
    await user.click(add());
    await screen.findByText('1 book added to your library.');
    // The search for the book just added waits its turn.
    expect(await screen.findByText(/of 2/)).toBeVisible();
    held.resolve(undefined);

    expect(await screen.findByText('Found 2 covers.')).toBeVisible();
    expect(searched).toEqual([edition.id, other.id]);
    expect(most).toBe(1);
  });
});

describe('looking over a long export', () => {
  it('searches for a title as it is written, without what is added to it', async () => {
    fakeLibrary();
    emptyCatalogue();
    const asked: (string | null)[] = [];
    server.use(
      http.get(urlSearch, ({ request }) => {
        asked.push(new URL(request.url).searchParams.get('q'));
        return HttpResponse.json({ editions: [], more: false });
      }),
    );
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    const books = [{ ASIN: 'B000000009', Title: 'The Queen’s Gambit (Unabridged), Book 2' }];
    const zip = await aZip({ 'x/Library.csv': aLibraryCsv(books) });

    await user.upload(await screen.findByLabelText('Your Audible file'), new File([zip], 'Audible.zip'));
    await checked();

    expect(asked).toEqual(['The Queen’s Gambit']);
  });

  it.each([
    ['of the very same length', 600, true],
    ['a few minutes apart', 603, false],
  ])('suggests a “(novel)” with its Author written otherwise only when %s', async (_, minutes, isSuggested) => {
    fakeLibrary();
    emptyCatalogue();
    const { edition } = anItem('The Salt Lantern (novel)', { format: 'audio', author: '미라' });
    server.use(http.get(urlSearch, () => HttpResponse.json({ editions: [{ ...edition, duration_minutes: minutes }], more: false })));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await upload(user);

    expect(screen.queryAllByRole('checkbox', { name: /^Same recording as/ })).toHaveLength(isSuggested ? 1 : 0);
  });

  it.each([
    ['another number in its title', 'Ashfall (Ember, Book 2)', [], false],
    ['the same number in its title', 'Ashfall (Ember, Book 1)', [], true],
    ['no number', 'Ashfall', [], true],
    ['another place in the Series', 'Ashfall', [{ series_id: 's-1', name: 'Ember', position: 2 }], false],
    ['the same place in the Series', 'Ashfall', [{ series_id: 's-1', name: 'Ember', position: 1 }], true],
  ])('tells volumes apart: an Edition with %s', async (_, title, series, isSuggested) => {
    fakeLibrary();
    emptyCatalogue();
    const { edition } = anItem(title, { format: 'audio', author: '미라' });
    server.use(http.get(urlSearch, () => HttpResponse.json({ editions: [{ ...edition, series }], more: false })));
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    const written = { 'Book Series Info': 'asin:B000000000,title:Ember', Subtitle: 'Ember, Book 1', Authors: '미라' };
    const books = [{ ASIN: 'B000000009', Title: 'Ashfall', ...written }];
    const zip = await aZip({ 'x/Library.csv': aLibraryCsv(books) });

    await user.upload(await screen.findByLabelText('Your Audible file'), new File([zip], 'Audible.zip'));
    await checked();

    expect(screen.queryAllByRole('checkbox', { name: /^Same recording as/ })).toHaveLength(isSuggested ? 1 : 0);
  });

  it('goes on from the book it failed on', async () => {
    fakeLibrary();
    emptyCatalogue();
    const asked: unknown[] = [];
    let isDown = true;
    server.use(
      http.get(urlByAsin, ({ params }) => {
        asked.push(params['asin']);
        const isFailing = params['asin'] === 'B000000002' && isDown;
        return problemResponse(isFailing ? aProblem(500, 'internal') : aProblem(404, 'not_found'));
      }),
    );
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });
    await user.upload(await screen.findByLabelText('Your Audible file'), await anExport());
    await screen.findByRole('button', { name: 'Try again' });
    // What was checked stays.
    expect(screen.getByRole('checkbox', { name: 'The Salt Lantern' })).toBeVisible();

    isDown = false;
    await user.click(screen.getByRole('button', { name: 'Try again' }));

    expect(await screen.findByRole('checkbox', { name: 'Borrowed Time' })).toBeVisible();
    expect(asked).toEqual(['B000000001', 'B000000002', 'B000000002']);
  });

  it('ticks a whole group, takes dates off and back, and asks before being left', async () => {
    fakeLibrary();
    emptyCatalogue();
    const { user, router } = renderApp('/library/add/audible', { languages: ['en'] });
    await upload(user);

    const unticked = screen.getByRole('region', { name: 'Not bought (1)' });
    await user.click(within(unticked).getByRole('button', { name: 'Select all' }));
    expect(screen.getByRole('checkbox', { name: 'Borrowed Time' })).toBeChecked();

    await user.click(screen.getByRole('button', { name: 'Remove the dates of The Salt Lantern' }));
    expect(screen.getByText('Finished, date unknown')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Put back the dates of The Salt Lantern' }));
    expect(screen.getByText(/^Read from .* to .*2025$/)).toBeVisible();

    await user.click(screen.getByRole('link', { name: 'Add a book' }));
    expect(await screen.findByRole('alertdialog')).toBeVisible();
    expect(router.state.location.pathname).toBe('/library/add/audible');
  });
});
