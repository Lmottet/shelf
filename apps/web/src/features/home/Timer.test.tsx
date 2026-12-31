import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse, type HttpHandler, type HttpResponseResolver } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import {
  getGetRunningSittingUrl,
  getPauseSittingUrl,
  getRemoveSittingUrl,
  getResumeSittingUrl,
  getStartSittingUrl,
  getStopSittingUrl,
  getUpdateSittingUrl,
} from '@shelf/contract';
import type { RunningSitting, Sitting } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const [get, post, patch, del] = (['get', 'post', 'patch', 'delete'] as const).map(
  (method) => (path: string, resolver: HttpResponseResolver) => http[method](apiUrl(path), resolver),
) as [Handle, Handle, Handle, Handle];
type Handle = (path: string, resolver: HttpResponseResolver) => HttpHandler;

/** Minutes ago, to the second. */
const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

/** A timer on a book being read, at page 40; none is asked of one whose Reading ended. */
function runningOn(book: ReturnType<typeof anItem>, started_at = ago(35)): RunningSitting {
  return {
    paused_seconds: 0,
    asks: book.reading_status === 'reading' ? { unit: 'page', current: 40 } : null,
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
        paused_seconds: 0,
        asks: { unit: 'page', current: null },
        id: 'new',
        started_at: ago(0),
        item_id: String(params['id']),
        reading_id: String(params['readingId']),
        edition_id: 'e',
        title: 'x',
      };
      return HttpResponse.json({ id: 'new', started_at: ago(0), ended_at: null, paused_seconds: 0 }, { status: 201 });
    }),
    post(getStopSittingUrl(':id', ':readingId', ':sittingId'), async ({ request, params }) => {
      const times = (await request.json()) as Partial<Sitting>;
      asked.push(['stop', String(params['id']), times]);
      if (isTooLong && !times.ended_at) return problemResponse(aProblem(422, 'sitting_too_long'));
      const started_at = held.running?.started_at ?? ago(35);
      held.running = null;
      return HttpResponse.json({ id: 's', started_at, ended_at: times.ended_at ?? ago(0), paused_seconds: 0, read_minutes: 35 });
    }),
    post(getPauseSittingUrl(':id', ':readingId', ':sittingId'), () => {
      asked.push(['pause']);
      if (held.running) held.running = { ...held.running, paused_at: ago(0) };
      return HttpResponse.json({ id: 's', started_at: ago(35), ended_at: null, paused_at: ago(0), paused_seconds: 0 });
    }),
    post(getResumeSittingUrl(':id', ':readingId', ':sittingId'), () => {
      asked.push(['resume']);
      if (held.running) held.running = { ...held.running, paused_at: null };
      return HttpResponse.json({ id: 's', started_at: ago(35), ended_at: null, paused_seconds: 0 });
    }),
    patch(getUpdateSittingUrl(':id', ':readingId', ':sittingId'), async ({ request }) => {
      const times = (await request.json()) as Partial<Sitting>;
      asked.push(['fix', times]);
      return HttpResponse.json({ id: 's', started_at: ago(35), ended_at: ago(0), paused_seconds: 0, read_minutes: 35, ...times });
    }),
  );
  return asked;
}

beforeEach(() => {
  localStorage.clear();
});

describe('The timer on Home', () => {
  it('starts in one press and asks where you are to stop', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer();
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Start timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    const card = screen.getByRole('button', { name: 'Stop and save' }).closest('form') ?? document.body;
    await user.click(within(card).getByRole('button', { name: 'Stop and save' }));
    expect(within(card).getByRole('alert')).toBeVisible();
    await user.type(within(card).getByLabelText('Page'), '52');
    await user.click(within(card).getByRole('button', { name: 'Stop and save' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(screen.getByRole('button', { name: 'Start timer: Kindred' })).toBeVisible();
    expect(asked).toEqual([
      ['start', book.id],
      ['stop', book.id, expect.objectContaining({ position: 52 })],
    ]);
  });

  it('pauses and resumes without asking anything', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book) });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Pause timer: Kindred' }));
    expect(await screen.findByText(/^Paused · /)).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Resume timer: Kindred' }));

    expect(await screen.findByRole('button', { name: 'Pause timer: Kindred' })).toBeVisible();
    expect(asked).toEqual([['pause'], ['resume']]);
  });

  it('corrects only the time that was changed', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book) });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.click(screen.getByRole('button', { name: 'Stop and save' }));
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
      ['stop', first.id, { position: 40 }],
      ['start', second.id],
    ]);
  });

  it('asks for the end of a timer left running over a day', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book, '2026-01-10T19:00:00Z'), isTooLong: true });
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    expect(screen.queryByRole('button', { name: /^Pause/ })).not.toBeInTheDocument();
    const end = await screen.findByLabelText('End');
    expect(end).toHaveValue('');
    await user.type(end, '2026-01-10T21:00');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(asked.at(-1)).toEqual(['stop', book.id, { ended_at: '2026-01-10T20:00:00.000Z', position: 40 }]);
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

  it('keeps what was typed when the end of an old timer is refused', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    timer({ running: runningOn(book, '2026-01-10T19:00:00Z'), isTooLong: true });
    server.use(
      post(getStopSittingUrl(':id', ':readingId', ':sittingId'), async ({ request }) => {
        const { ended_at } = (await request.json()) as Partial<Sitting>;
        return problemResponse(aProblem(422, ended_at ? 'sitting_overlap' : 'sitting_too_long'));
      }),
    );
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.type(await screen.findByLabelText('End'), '2026-01-10T21:00');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    expect(await screen.findByText('These times overlap another of your reading times.')).toBeVisible();
    expect(screen.getByLabelText('End')).toHaveValue('2026-01-10T21:00');
  });

  it('asks before discarding an old timer, and leaves nothing behind on Home', async () => {
    const book = anItem('Kindred', { finished: '2026-01-02' });
    fakeLibrary(book);
    timer({ running: runningOn(book, '2026-01-10T19:00:00Z'), isTooLong: true });
    let isRemoved = false;
    server.use(
      del(getRemoveSittingUrl(':id', ':readingId', ':sittingId'), () => {
        isRemoved = true;
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Discard' }));
    expect(isRemoved).toBe(false);
    server.use(get(getGetRunningSittingUrl(), () => HttpResponse.json({ sitting: null })));
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Discard' }));

    await waitFor(() => {
      expect(screen.queryByRole('link', { name: 'Kindred' })).not.toBeInTheDocument();
    });
  });

  it('says no longer that a discard failed once the timer is stopped', async () => {
    const book = anItem('Kindred', { finished: '2026-01-02' });
    fakeLibrary(book);
    timer({ running: runningOn(book, '2026-01-10T19:00:00Z'), isTooLong: true });
    server.use(del(getRemoveSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(409, 'conflict'))));
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Discard' }));
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Discard' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.type(screen.getByLabelText('End'), '2026-01-10T21:00');
    await user.click(screen.getByRole('button', { name: 'Save the times' }));

    await waitFor(() => {
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });
  });

  it('starts even when the other timer was stopped from another device', async () => {
    const [first, second] = [anItem('Kindred', { reading: true }), anItem('Piranesi', { reading: true })];
    fakeLibrary(first, second);
    const asked = timer({ running: runningOn(first) });
    server.use(post(getStopSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(409, 'sitting_stopped'))));
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Start timer: Piranesi' }));
    await user.click(await screen.findByRole('button', { name: 'Stop it and start' }));

    expect(await screen.findByRole('button', { name: 'Stop timer: Piranesi' })).toBeVisible();
    expect(asked).toEqual([['start', second.id]]);
  });
});

describe('The one position field of a card', () => {
  it('stands aside while the timer stops, and what was typed in it is what the stop starts from', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = timer({ running: runningOn(book) });
    const { user } = renderApp('/', en);

    const field = await screen.findByLabelText('Page');
    expect(screen.queryByRole('button', { name: 'Save where you are in Kindred' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Finish Kindred' })).not.toBeInTheDocument();
    await user.clear(field);
    await user.type(field, '61');
    await user.click(screen.getByRole('button', { name: 'Stop timer: Kindred' }));
    expect(screen.getAllByRole('textbox', { name: 'Page' })).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Stop and save' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(asked.at(-1)).toEqual(['stop', book.id, expect.objectContaining({ position: 61 })]);
  });
});

describe('A Stop that was refused, then cancelled', () => {
  it('does not bring back an older refusal', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    timer({ running: runningOn(book) });
    server.use(
      post(getPauseSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(503, 'unavailable'))),
      post(getStopSittingUrl(':id', ':readingId', ':sittingId'), () => problemResponse(aProblem(409, 'conflict'))),
    );
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Pause timer: Kindred' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Stop timer: Kindred' }));
    const card = screen.getByRole('button', { name: 'Stop and save' }).closest('form') ?? document.body;
    await user.type(within(card).getByLabelText('Page'), '52');
    await user.click(within(card).getByRole('button', { name: 'Stop and save' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(within(card).getByRole('button', { name: 'Cancel' }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
