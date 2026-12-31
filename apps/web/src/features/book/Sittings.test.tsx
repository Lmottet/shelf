import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse, type HttpHandler, type HttpResponseResolver } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddSittingUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getListBorrowedLoansUrl,
  getListItemLoansUrl,
  getListItemQuotesUrl,
  getListLibraryItemLoansUrl,
  getListLibraryItemProgressEntriesUrl,
  getListLibraryItemQuotesUrl,
  getListLibraryItemReadingsUrl,
  getListLibraryItemSittingsUrl,
  getListReadingsUrl,
  getListSittingsUrl,
  getRemoveSittingUrl,
  getUpdateSittingUrl,
  getViewLibraryUrl,
  type EditionHolders,
  type OwnLibraryItem,
  type Sitting,
} from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, aReading, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const [get, post, patch, del] = (['get', 'post', 'patch', 'delete'] as const).map(
  (method) => (path: string, resolver: HttpResponseResolver) => http[method](apiUrl(path), resolver),
) as [Handle, Handle, Handle, Handle];
type Handle = (path: string, resolver: HttpResponseResolver) => HttpHandler;
const nobody: EditionHolders = { owners: [], others: [], same_tome: [] };
/** 20:00 to 21:00 in Paris. */
const held: Sitting = { id: 's1', started_at: '2026-01-10T19:00:00Z', ended_at: '2026-01-10T20:00:00Z', paused_seconds: 0, read_minutes: 60 };

function reads(item: OwnLibraryItem, holders = nobody) {
  server.use(
    get(getGetEditionUrl(item.edition.id), () => HttpResponse.json(item.edition)),
    get(getGetEditionHoldersUrl(item.edition.id), () => HttpResponse.json(holders)),
    get(getListItemQuotesUrl(item.id), () => HttpResponse.json([])),
    get(getListItemLoansUrl(item.id), () => HttpResponse.json([])),
    get(getListBorrowedLoansUrl(), () => HttpResponse.json([])),
    get(getListReadingsUrl(item.id), () => HttpResponse.json([aReading(item)])),
  );
}

/** The reading times of the book's Reading, and what is asked of them. */
function sittings(item: OwnLibraryItem) {
  const list = { sittings: [held] };
  const asked: unknown[] = [];
  const reading = `${item.id}-r`;
  server.use(
    get(getListSittingsUrl(item.id, reading), () => HttpResponse.json(list.sittings)),
    post(getAddSittingUrl(item.id, reading), async ({ request }) => {
      const times = (await request.json()) as Sitting;
      asked.push(['add', times]);
      return HttpResponse.json({ ...times, id: 's2' }, { status: 201 });
    }),
    patch(getUpdateSittingUrl(item.id, reading, held.id), async ({ request }) => {
      const times = (await request.json()) as Partial<Sitting>;
      asked.push(['fix', times]);
      return HttpResponse.json({ ...held, ...times });
    }),
    del(getRemoveSittingUrl(item.id, reading, held.id), () => {
      asked.push(['remove']);
      list.sittings = [];
      return new HttpResponse(null, { status: 204 });
    }),
  );
  return asked;
}

async function openTimes() {
  const item = anItem('Kindred', { reading: true });
  fakeLibrary(item);
  reads(item);
  const asked = sittings(item);
  const { user } = renderApp(`/books/${item.edition.id}`, en);
  await user.click(await screen.findByRole('button', { name: /^Actions: / }));
  await user.click(await screen.findByRole('menuitem', { name: 'Reading times' }));
  await screen.findByText(/January 10.*· 1 h 00/);
  return { user, asked };
}

describe('The reading times of a book', () => {
  it('adds a past one', async () => {
    const { user, asked } = await openTimes();

    await user.click(screen.getByRole('button', { name: 'Add a reading time' }));
    await user.type(screen.getByLabelText('Start'), '2026-01-09T08:00');
    await user.type(screen.getByLabelText('End'), '2026-01-09T08:30');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByRole('button', { name: 'Add a reading time' })).toBeVisible();
    expect(asked).toEqual([['add', { started_at: '2026-01-09T07:00:00.000Z', ended_at: '2026-01-09T07:30:00.000Z' }]]);
  });

  it('corrects one', async () => {
    const { user, asked } = await openTimes();

    await user.click(screen.getByRole('button', { name: /^Edit: .*January 10/ }));
    const end = screen.getByLabelText('End');
    expect(end).toHaveValue('2026-01-10T21:00');
    await user.clear(end);
    await user.type(end, '2026-01-10T21:30');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByRole('button', { name: 'Add a reading time' })).toBeVisible();
    expect(asked).toEqual([['fix', { ended_at: '2026-01-10T20:30:00.000Z' }]]);
  });

  it('removes one after asking', async () => {
    const { user, asked } = await openTimes();

    await user.click(screen.getByRole('button', { name: /^Remove: .*January 10/ }));
    expect(asked).toEqual([]);
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remove' }));

    expect(await screen.findByText('No reading times yet.')).toBeVisible();
    expect(asked).toEqual([['remove']]);
  });

  it('are shown on another member’s copy', async () => {
    const item = anItem('Kindred', { finished: '2026-01-20' });
    fakeLibrary();
    reads(item, { ...nobody, owners: [{ library_id: 'lib-2', item_id: item.id, lent: false, user: { id: 'u-2', display_name: 'Grace' } }] });
    server.use(
      get(getViewLibraryUrl('lib-2'), () =>
        HttpResponse.json({ library: { id: 'lib-2', is_own: false, owner: { id: 'u-2', display_name: 'Grace' } }, items: [item] }),
      ),
      get(getListLibraryItemQuotesUrl('lib-2', item.id), () => HttpResponse.json([])),
      get(getListLibraryItemLoansUrl('lib-2', item.id), () => HttpResponse.json([])),
      get(getListLibraryItemReadingsUrl('lib-2', item.id), () => HttpResponse.json([aReading(item, item.current_reading ?? {})])),
      get(getListLibraryItemProgressEntriesUrl('lib-2', item.id, `${item.id}-r`), () => HttpResponse.json([])),
      get(getListLibraryItemSittingsUrl('lib-2', item.id, `${item.id}-r`), () => HttpResponse.json([held])),
    );
    const { user } = renderApp(`/books/${item.edition.id}?with=lib-2`, en);

    await user.click(await screen.findByRole('button', { name: /^Progress: / }));

    expect(await screen.findByText(/January 10.*· 1 h 00/)).toBeVisible();
  });
});

describe('A reading time that could not be removed', () => {
  it('says so no longer once another is saved', async () => {
    const { user } = await openTimes();
    server.use(del(getRemoveSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(409, 'conflict'))));

    await user.click(screen.getByRole('button', { name: /^Remove: .*January 10/ }));
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remove' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Add a reading time' }));
    await user.type(screen.getByLabelText('Start'), '2026-01-09T08:00');
    await user.type(screen.getByLabelText('End'), '2026-01-09T08:30');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByRole('button', { name: 'Add a reading time' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('A reading time that could not be added', () => {
  it('says why the removal that followed was refused instead', async () => {
    const { user } = await openTimes();
    server.use(
      post(getAddSittingUrl(':id', ':readingId'), () => problemResponse(aProblem(503, 'unavailable'))),
      del(getRemoveSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(409, 'conflict'))),
    );

    await user.click(screen.getByRole('button', { name: 'Add a reading time' }));
    await user.type(screen.getByLabelText('Start'), '2026-01-09T08:00');
    await user.type(screen.getByLabelText('End'), '2026-01-09T08:30');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));
    const alert = await screen.findByRole('alert');
    const first = alert.textContent;
    await user.click(screen.getByRole('button', { name: /^Remove: .*January 10/ }));
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remove' }));

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).not.toBe(first);
    });
  });
});
