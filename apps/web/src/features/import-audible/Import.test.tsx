import { screen } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getAddLibraryItemUrl, getCreateReadingUrl, getGetEditionByAsinUrl, getPutEditionByAsinUrl, getSearchEditionsUrl } from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { aHistoryCsv, aLibraryCsv, aZip, listened } from '@/test/audible';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const BOOKS = [
  { ASIN: 'B000000001', Title: 'The Salt Lantern', 'Is Finished': 'Yes', 'Book Series Info': 'asin:B1,title:Tides', Subtitle: 'Book 2' },
  { ASIN: 'B000000002', Title: 'Borrowed Time', 'Acquisition Method': 'Not Available' },
];
const HISTORY = [listened('B000000001', '2025-01-05', 0, 100)];
const urlSearch = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
const urlByAsin = apiUrl(getGetEditionByAsinUrl(':asin'));
const urlPutByAsin = apiUrl(getPutEditionByAsinUrl(':asin'));
const urlAddItem = apiUrl(getAddLibraryItemUrl());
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
      sent.push([params.asin, await request.json()]);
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
