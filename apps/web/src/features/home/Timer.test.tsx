import { screen } from '@testing-library/react';
import { http, HttpResponse, type HttpHandler, type HttpResponseResolver } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import { getGetRunningSittingUrl, getStartSittingUrl, getStopSittingUrl, getUpdateSittingUrl } from '@shelf/contract';
import type { RunningSitting, Sitting } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const [get, post, patch] = (['get', 'post', 'patch'] as const).map(
  (method) => (path: string, resolver: HttpResponseResolver) => http[method](apiUrl(path), resolver),
) as [Handle, Handle, Handle];
type Handle = (path: string, resolver: HttpResponseResolver) => HttpHandler;

/** Minutes ago, to the second. */
const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

function runningOn(book: ReturnType<typeof anItem>, started_at = ago(35)): RunningSitting {
  return {
    id: `${book.id}-s`,
    started_at,
    item_id: book.id,
    reading_id: `${book.id}-r`,
    edition_id: book.edition.id,
    title: book.edition.title,
  };
}

/** Holds the one timer, and records what is asked of it. */
function timer({ running = null, isTooLong = false }: { running?: RunningSitting | null; isTooLong?: boolean } = {}) {
  const held = { running };
  const asked: unknown[] = [];
  server.use(
    get(getGetRunningSittingUrl(), () => HttpResponse.json({ sitting: held.running })),
    post(getStartSittingUrl(':id', ':readingId'), ({ params }) => {
      asked.push(['start', String(params['id'])]);
      held.running = {
        id: 'new',
        started_at: ago(0),
        item_id: String(params['id']),
        reading_id: String(params['readingId']),
        edition_id: 'e',
        title: 'x',
      };
      return HttpResponse.json({ id: 'new', started_at: ago(0), ended_at: null }, { status: 201 });
    }),
    post(getStopSittingUrl(':id', ':readingId', ':sittingId'), async ({ request, params }) => {
      const times = (await request.json()) as Partial<Sitting>;
      asked.push(['stop', String(params['id']), times]);
      if (isTooLong && !times.ended_at) return problemResponse(aProblem(422, 'sitting_too_long'));
      const started_at = held.running?.started_at ?? ago(35);
      held.running = null;
      return HttpResponse.json({ id: 's', started_at, ended_at: times.ended_at ?? ago(0) });
    }),
    patch(getUpdateSittingUrl(':id', ':readingId', ':sittingId'), async ({ request }) => {
      const times = (await request.json()) as Partial<Sitting>;
      asked.push(['fix', times]);
      return HttpResponse.json({ id: 's', started_at: ago(35), ended_at: ago(0), ...times });
    }),
  );
  return asked;
}

beforeEach(() => {
  localStorage.clear();
});

describe('The timer on Home', () => {
  it('starts in one press and stops in one press', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer();
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Start timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Start timer: Kindred' })).toBeVisible();
    expect(asked).toEqual([
      ['start', book.id],
      ['stop', book.id, {}],
    ]);
  });

  it('corrects only the time that was changed', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book) });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Fix the times' }));
    const start = screen.getByLabelText('Start');
    await user.clear(start);
    await user.type(start, '2026-01-10T20:00');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    // 20:00 in Paris in winter.
    expect(asked.at(-1)).toEqual(['fix', { started_at: '2026-01-10T19:00:00.000Z' }]);
  });

  it('asks before stopping the timer of another book to start one', async () => {
    const [first, second] = [anItem('Kindred', { reading: true }), anItem('Piranesi', { reading: true })];
    fakeLibrary(first, second);
    const asked = timer({ running: runningOn(first) });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Start timer: Piranesi' }));
    expect(asked).toEqual([]);
    await user.click(await screen.findByRole('button', { name: 'Stop it and start' }));

    expect(await screen.findByRole('button', { name: 'Stop timer: Piranesi' })).toBeVisible();
    expect(asked).toEqual([
      ['stop', first.id, {}],
      ['start', second.id],
    ]);
  });

  it('asks for the end of a timer left running over a day', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book, '2026-01-10T19:00:00Z'), isTooLong: true });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    const end = await screen.findByLabelText('End');
    expect(end).toHaveValue('');
    await user.type(end, '2026-01-10T21:00');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(asked.at(-1)).toEqual(['stop', book.id, { ended_at: '2026-01-10T20:00:00.000Z' }]);
  });

  it('can still be stopped once its book is finished', async () => {
    const book = anItem('Kindred', { finished: '2026-01-02' });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book) });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(asked).toEqual([['stop', book.id, {}]]);
  });
});
