import { screen } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddLibraryItemUrl,
  getCreateReadingUrl,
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

async function anExport() {
  const files = { 'x/Library.csv': aLibraryCsv(BOOKS), 'x/Listening History.csv': aHistoryCsv(HISTORY) };
  const zip = await aZip(files);
  return new File([zip], 'Audible.zip');
}

/** A catalogue with neither book, recording what is written. */
function emptyCatalogue() {
  const sent: unknown[] = [];
  const item = anItem('The Salt Lantern', { format: 'audio' });
  server.use(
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
  return { sent, item };
}

describe('importing from Audible', () => {
  it('shows the books for review, then adds those ticked with their Series and dates', async () => {
    fakeLibrary();
    const { sent, item } = emptyCatalogue();
    const { user } = renderApp('/library/add/audible', { languages: ['en'] });

    await user.upload(await screen.findByLabelText('Your Audible file'), await anExport());

    expect(await screen.findByRole('checkbox', { name: 'The Salt Lantern' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Borrowed Time' })).not.toBeChecked();
    expect(screen.getByText(/^Read from .* to .*2025$/)).toBeVisible();
    expect(screen.getByRole('textbox', { name: 'Number of The Salt Lantern in Tides' })).toHaveValue('2');

    await user.click(screen.getByRole('button', { name: 'Add 1 book' }));

    expect(await screen.findByText('1 book added to your library.')).toBeVisible();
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
  await screen.findByRole('checkbox', { name: 'The Salt Lantern' });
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

    if (!isAccepted) await user.click(screen.getByRole('checkbox', { name: /^Same book as/ }));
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

    expect(screen.getByRole('checkbox', { name: 'The Salt Lantern' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Add 0 books' })).toBeDisabled();
    expect(sent).toEqual([]);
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
    await screen.findByRole('checkbox', { name: 'The Salt Lantern' });

    await user.click(add());

    expect(await screen.findByText('1 book you already had marked as read.')).toBeVisible();
    expect(sent).toEqual([{ started_on: '2026-02-01', finished_on: '2026-02-01', outcome: 'finished' }]);
  });
});
