import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import { getAddProgressEntryUrl, getAnswerMeetingUrl, getListLibraryItemsUrl, getUpdateReadingUrl } from '@shelf/contract';
import type { MeetingSummary, OwnLibraryItem } from '@shelf/contract/model';

import { today } from '@/domain/library-item/item';
import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { badgesHandler, meetingHandlers, statsHandler } from '@/test/home';
import { anItem, aReading, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

/** A day counted from today, the club's as the app counts it: UTC is a day behind for part of each night. */
const day = (from: number) => new Date(Date.parse(today()) + from * 86_400_000).toISOString().slice(0, 10);

function aBook(title: string, position: number, on: string, pages = 300): OwnLibraryItem {
  return { ...anItem(title, { reading: true, pages }), progress: { unit: 'page', position, on, percent: Math.round((position / pages) * 100) } };
}

/** An instant some days from now. */
const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();

function aMeeting(changes: Partial<MeetingSummary> = {}): MeetingSummary {
  const startsAt = changes.starts_at ?? inDays(5);
  const isPast = Date.parse(startsAt) <= Date.now();
  return {
    id: 'm1',
    starts_at: startsAt,
    has_started: isPast,
    is_over: isPast,
    counts: { going: 0, not_going: 0 } as MeetingSummary['counts'],
    references: [],
    club: { id: 'c1', name: 'Les mardis' },
    can_manage: false,
    ...changes,
  };
}

const titles = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);

/** Takes a progress entry for a book of `held`, keeps it there, and records what was sent. */
function progressHandler(held: { items: OwnLibraryItem[] }) {
  const sent: unknown[] = [];
  const urlAddProgressEntry = apiUrl(getAddProgressEntryUrl(':id', ':readingId'));
  server.use(
    http.post<{ id: string }>(urlAddProgressEntry, async ({ request, params }) => {
      const body = (await request.json()) as { on: string; position: number };
      sent.push(body);
      const progress = { unit: 'page' as const, position: body.position, on: body.on, percent: null };
      held.items = held.items.map((item) => (item.id === params.id ? { ...item, progress } : item));
      return HttpResponse.json({ id: 'p', created_at: new Date().toISOString(), ...progress }, { status: 201 });
    }),
  );
  return sent;
}

beforeEach(() => {
  localStorage.clear();
});

describe('Home', () => {
  it('lists the books being read, the last logged first', async () => {
    fakeLibrary(aBook('Kindred', 58, day(-9)), anItem('Unread'), aBook('Piranesi', 134, day(-1), 272));
    renderApp('/', en);

    expect(await screen.findByRole('link', { name: 'Piranesi' })).toBeVisible();
    expect(titles()).toEqual(['Piranesi', 'Kindred']);
    expect(screen.getByText('p. 134 of 272 · 49%')).toBeVisible();
  });

  it('invites to add a book when the Library is empty, and shows no number and no Meeting', async () => {
    fakeLibrary();
    renderApp('/', en);

    expect(await screen.findByText('Your next read starts here.')).toBeVisible();
    expect(screen.getAllByRole('link', { name: 'Add a book' }).length).toBeGreaterThan(0);
    expect(screen.queryByRole('region', { name: 'Your reading' })).not.toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Les mardis' })).not.toBeInTheDocument();
  });

  it('leads to My library when nothing is being read', async () => {
    fakeLibrary(anItem('Unread'));
    renderApp('/', en);
    expect(await screen.findByRole('link', { name: 'Pick a book' })).toHaveAttribute('href', '/library');
  });

  it('logs a page dated today, keeps the book in place, and asks "Finished?" at the last page', async () => {
    const first = aBook('Piranesi', 134, day(-1), 272);
    const second = aBook('Kindred', 58, day(-9));
    const sent = progressHandler(fakeLibrary(first, second));
    const { user } = renderApp('/', en);

    const title = await screen.findByRole('link', { name: 'Kindred' });
    const card = title.closest('li') as HTMLElement;
    const field = within(card).getByLabelText('Page');
    expect(field).toHaveValue('58');
    await user.clear(field);
    await user.type(field, '300{Enter}');

    expect(await within(card).findByText('Finished?')).toBeVisible();
    expect(sent).toEqual([{ on: day(0), position: 300 }]);
    expect(within(card).getByText('p. 300 of 300')).toBeVisible();
    expect(titles()).toEqual(['Piranesi', 'Kindred']);
  });

  it('says under the field why a position was refused, keeping what was typed', async () => {
    fakeLibrary(aBook('Piranesi', 134, day(-1), 272));
    const urlAddProgressEntry = apiUrl(getAddProgressEntryUrl(':id', ':readingId'));
    server.use(http.post(urlAddProgressEntry, () => problemResponse(aProblem(422, 'progress_out_of_bounds'))));
    const { user } = renderApp('/', en);

    const field = await screen.findByLabelText('Page');
    await user.clear(field);
    await user.type(field, '999{Enter}');

    expect(await screen.findByText('This position is outside the length of the book.')).toBeVisible();
    expect(field).toHaveValue('999');
  });

  it('asks for hours and minutes on an audiobook', async () => {
    const book = anItem('Circe', { reading: true, format: 'audio' });
    const sent = progressHandler(fakeLibrary({ ...book, progress: { unit: 'remaining_minutes', position: 250, on: day(-1) } }));
    const { user } = renderApp('/', en);

    expect(await screen.findByLabelText('Hours')).toHaveValue('4');
    const minutes = screen.getByLabelText('Minutes');
    expect(minutes).toHaveValue('10');
    await user.clear(minutes);
    await user.type(minutes, '5{Enter}');

    await waitFor(() => {
      expect(sent).toEqual([expect.objectContaining({ position: 245 })]);
    });
  });

  it('asks before leaving with a position typed and not saved', async () => {
    fakeLibrary(aBook('Piranesi', 134, day(-1), 272));
    const { user, router } = renderApp('/', en);

    await user.type(await screen.findByLabelText('Page'), '5');
    await user.click(screen.getByRole('link', { name: 'Piranesi' }));

    expect(await screen.findByRole('alertdialog')).toBeVisible();
    expect(router.state.location.pathname).toBe('/');
  });

  it('finishes a book in one press, and takes its rating where it stands', async () => {
    const book = aBook('Piranesi', 134, day(-1), 272);
    const held = fakeLibrary(book);
    const urlUpdateReading = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(urlUpdateReading, () => {
        const reading = aReading(book, { finished_on: day(0), outcome: 'finished' });
        held.items = [{ ...book, reading_status: 'finished', progress: null, current_reading: reading }];
        return HttpResponse.json(reading);
      }),
    );
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'Finish Piranesi' }));

    expect(await screen.findByText('Finished. Rate it?')).toBeVisible();
    expect(screen.getByRole('group', { name: 'Your rating of Piranesi' })).toBeVisible();
    expect(screen.queryByLabelText('Page')).not.toBeInTheDocument();
  });

  it('keeps a book abandoned from its menu, so that it can be taken back', async () => {
    const book = aBook('Piranesi', 134, day(-1), 272);
    const held = fakeLibrary(book);
    const urlUpdateReading = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(urlUpdateReading, () => {
        const reading = aReading(book, { finished_on: day(0), outcome: 'abandoned' });
        held.items = [{ ...book, reading_status: 'abandoned', progress: null, current_reading: reading }];
        return HttpResponse.json(reading);
      }),
    );
    const { user } = renderApp('/', en);

    await user.click(await screen.findByRole('button', { name: 'More actions: Piranesi' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Abandon reading' }));

    expect(await screen.findByRole('button', { name: 'Undo: Piranesi' })).toBeVisible();
    expect(screen.getByRole('link', { name: 'Piranesi' })).toBeVisible();
  });

  it('brings back a book finished elsewhere yesterday, once', async () => {
    fakeLibrary(anItem('Piranesi', { finished: day(-1) }));
    const first = renderApp('/', en);
    expect(await screen.findByText('Finished. Rate it?')).toBeVisible();
    first.unmount();

    renderApp('/', en);
    expect(await screen.findByRole('link', { name: 'Pick a book' })).toBeVisible();
    expect(screen.queryByText('Finished. Rate it?')).not.toBeInTheDocument();
  });

  it('shows the next Meeting with who is going, and saves your Answer', async () => {
    fakeLibrary(aBook('Piranesi', 134, day(-1), 272));
    let meeting = aMeeting({ place: 'Chez Nadia' });
    const sent: unknown[] = [];
    const urlAnswerMeeting = apiUrl(getAnswerMeetingUrl('m1'));
    server.use(
      ...meetingHandlers(() => [meeting], ['Nadia', 'Tom']),
      http.put(urlAnswerMeeting, async ({ request }) => {
        sent.push(await request.json());
        meeting = { ...meeting, my_answer: 'going' };
        return HttpResponse.json(meeting);
      }),
    );
    const { user } = renderApp('/', en);

    expect(await screen.findByText('Chez Nadia')).toBeVisible();
    expect(await screen.findByText('Going: Nadia and Tom')).toBeVisible();
    expect(screen.getByRole('button', { name: /^Book club .*Answer$/ })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Going' }));

    expect(await screen.findByRole('button', { name: /^Book club .*You’re going$/ })).toBeVisible();
    expect(screen.getByRole('button', { name: 'Going' })).toHaveAttribute('aria-pressed', 'true');
    expect(sent).toEqual([{ going: true }]);
  });

  it('keeps a cancelled Meeting, followed by the next one held', async () => {
    fakeLibrary();
    const later = aMeeting({ id: 'm2', starts_at: inDays(20), place: 'At Tom’s' });
    const cancelled = aMeeting({ cancelled_at: inDays(0) });
    server.use(...meetingHandlers(() => [cancelled, later]));
    renderApp('/', en);

    expect(await screen.findByText('Cancelled')).toBeVisible();
    expect(screen.getByText('At Tom’s')).toBeVisible();
  });

  it('shows the goal and the Streak, and a new Badge once', async () => {
    fakeLibrary();
    server.use(
      statsHandler({ goal: { unit: 'books', target: 24, progress: 3 } }),
      badgesHandler({ streak: { current: 7, longest: 9 }, badges: [{ key: 'streak_7', earned_on: day(0) }] }),
    );
    const first = renderApp('/', en);

    const numbers = await screen.findByRole('region', { name: 'Your reading' });
    expect(within(numbers).getByRole('link', { name: '3 of 24 books this year' })).toHaveAttribute('href', '/stats');
    expect(within(numbers).getByRole('link', { name: '7 days in a row' })).toBeVisible();
    expect(within(numbers).getByText('New badge: 7 days in a row.')).toBeVisible();
    first.unmount();

    renderApp('/', en);
    await screen.findByRole('region', { name: 'Your reading' });
    expect(screen.queryByText('New badge: 7 days in a row.')).not.toBeInTheDocument();
  });

  it('loads and fails its parts on their own', async () => {
    fakeLibrary();
    const urlListLibraryItems = apiUrl(getListLibraryItemsUrl());
    server.use(
      http.get(urlListLibraryItems, () => problemResponse(aProblem(500, 'internal'))),
      ...meetingHandlers(() => [aMeeting({ place: 'Chez Nadia' })]),
    );
    renderApp('/', en);

    expect(await screen.findByRole('button', { name: 'Try again' })).toBeVisible();
    expect(screen.getByText('Chez Nadia')).toBeVisible();
  });
});
