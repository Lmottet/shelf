import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import { getAnswerMeetingUrl, getGetEditionUrl, getGetMeetingUrl, getListMeetingsUrl } from '@shelf/contract';
import type { Meeting, MeetingSummary } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary, quotesAndLoans } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';
import { formatMeetingDay } from '@/utils/format';

const en = { languages: ['en'] };

/** An instant some days from now. */
const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();

function aMeeting(changes: Partial<Meeting> = {}): Meeting {
  const startsAt = changes.starts_at ?? inDays(5);
  const isPast = Date.parse(startsAt) <= Date.now();
  return {
    id: 'm1',
    starts_at: startsAt,
    has_started: isPast,
    is_over: isPast,
    counts: { going: 0, not_going: 0, no_answer: 0 },
    references: [],
    going: [],
    not_going: [],
    club: { id: 'c1', name: 'Les mardis' },
    can_manage: false,
    ...changes,
  };
}

const answerOf = (name: string, isByAdmin = false) => ({ set_by_admin: isByAdmin, user: { id: name, display_name: name } });

/** Serves what is held. An Answer is saved in it, or refused with `refusal` after `change`. */
function fakeMeetings(meetings: Meeting[], refusal?: { code: 'meeting_cancelled' | 'meeting_started'; change: Partial<Meeting> }) {
  fakeLibrary();
  const held = { meetings, sent: [] as unknown[] };
  const find = (id: string) => held.meetings.find((meeting) => meeting.id === id);
  const listUrl = apiUrl(getListMeetingsUrl());
  const meetingUrl = apiUrl(getGetMeetingUrl(':id'));
  const answerUrl = apiUrl(getAnswerMeetingUrl(':id'));
  server.use(
    http.get(listUrl, () => HttpResponse.json(held.meetings satisfies MeetingSummary[])),
    http.get<{ id: string }>(meetingUrl, ({ params }) => {
      const meeting = find(params.id);
      return meeting ? HttpResponse.json(meeting) : problemResponse(aProblem(404, 'not_found'));
    }),
    http.put<{ id: string }>(answerUrl, async ({ request, params }) => {
      const body = (await request.json()) as { going: boolean };
      held.sent.push(body);
      const change = refusal?.change ?? { my_answer: body.going ? ('going' as const) : ('not_going' as const) };
      held.meetings = held.meetings.map((meeting) => (meeting.id === params.id ? { ...meeting, ...change } : meeting));
      return refusal ? problemResponse(aProblem(409, refusal.code)) : HttpResponse.json(find(params.id));
    }),
  );
  return held;
}

const card = (section: HTMLElement, text: string) => within(section).getByText(text).closest('li') as HTMLElement;

describe('Book clubs', () => {
  it('lists upcoming Meetings soonest first, then past ones newest first', async () => {
    fakeMeetings([
      aMeeting({ id: 'later', starts_at: inDays(40), place: 'At Tom’s' }),
      aMeeting({ id: 'soon', place: 'Chez Nadia', counts: { going: 3, not_going: 0, no_answer: 1 } }),
      aMeeting({ id: 'old', starts_at: inDays(-60), place: 'The library' }),
      aMeeting({ id: 'recent', starts_at: inDays(-10), place: 'The café', my_answer: 'going' }),
    ]);
    renderApp('/meetings', en);

    const upcoming = await screen.findByRole('region', { name: 'Upcoming' });
    const past = screen.getByRole('region', { name: 'Past' });
    expect(
      within(upcoming)
        .getAllByText(/Chez Nadia|At Tom’s/)
        .map((place) => place.textContent),
    ).toEqual(['Chez Nadia', 'At Tom’s']);
    expect(
      within(past)
        .getAllByText(/The café|The library/)
        .map((place) => place.textContent),
    ).toEqual(['The café', 'The library']);
    expect(within(card(upcoming, 'Chez Nadia')).getByText('3 going')).toBeVisible();
    expect(within(card(past, 'The café')).getByText('You’re going.')).toBeVisible();
    expect(within(past).queryByRole('button')).not.toBeInTheDocument();
  });

  it('says so when nothing is planned, and keeps a cancelled Meeting at its date', async () => {
    fakeMeetings([aMeeting({ starts_at: inDays(-3), cancelled_at: inDays(-9) })]);
    renderApp('/meetings', en);

    expect(await screen.findByText('No meeting planned yet. The next one will show up here.')).toBeVisible();
    const past = screen.getByRole('region', { name: 'Past' });
    expect(within(past).getByText('Cancelled')).toBeVisible();
  });

  it('saves your Answer from the list', async () => {
    const held = fakeMeetings([aMeeting()]);
    const { user } = renderApp('/meetings', en);

    await user.click(await screen.findByRole('button', { name: 'Not going' }));

    expect(screen.getByRole('button', { name: 'Not going' })).toHaveAttribute('aria-pressed', 'true');
    await waitFor(() => {
      expect(held.sent).toEqual([{ going: false }]);
    });
  });

  it('flips a refused Answer back, says why and reads the list again', async () => {
    fakeMeetings([aMeeting()], { code: 'meeting_cancelled', change: { cancelled_at: inDays(0) } });
    const { user } = renderApp('/meetings', en);

    await user.click(await screen.findByRole('button', { name: 'Going' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('This meeting is cancelled.');
    expect(await screen.findByText('Cancelled')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Going' })).not.toBeInTheDocument();
  });

  it('closes the choice when the server says the Meeting has started', async () => {
    fakeMeetings([aMeeting()], { code: 'meeting_started', change: {} });
    const { user } = renderApp('/meetings', en);

    await user.click(await screen.findByRole('button', { name: 'Going' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('This meeting has started.');
    expect(screen.queryByRole('button', { name: 'Going' })).not.toBeInTheDocument();
  });

  it('keeps the list beside the Meeting opened from it', async () => {
    const soon = inDays(5);
    fakeMeetings([aMeeting({ starts_at: soon, place: 'Chez Nadia' }), aMeeting({ id: 'm2', starts_at: inDays(30), place: 'At Tom’s' })]);
    const { user, router } = renderApp('/meetings', en);

    const day = formatMeetingDay(soon, 'en', Date.now());
    await user.click(await screen.findByRole('link', { name: day }));

    const beside = await screen.findByRole('navigation', { name: 'Your list' });
    expect(router.state.location.pathname).toBe('/meetings/m1');
    expect(within(beside).getAllByRole('link')).toHaveLength(2);
    expect(within(beside).getByText('At Tom’s')).toBeInTheDocument();
  });
});

describe('A Meeting', () => {
  it('keeps a Meeting’s books beside the one opened from it', async () => {
    const piranesi = anItem('Piranesi');
    const kindred = anItem('Kindred');
    const references = [piranesi, kindred].map(({ edition }) => ({ kind: 'edition' as const, edition }));
    fakeMeetings([aMeeting({ references })]);
    fakeLibrary(piranesi, kindred);
    const editionUrl = apiUrl(getGetEditionUrl(piranesi.edition.id));
    server.use(http.get(editionUrl, () => HttpResponse.json(piranesi.edition)));
    server.use(...quotesAndLoans(piranesi));
    const { user } = renderApp('/meetings/m1', en);

    await user.click(await screen.findByRole('link', { name: 'Piranesi' }));

    const list = await screen.findByRole('navigation', { name: 'Your list' });
    expect(within(list).getByRole('link', { name: /Kindred/ })).toBeInTheDocument();
  });

  it('shows the books with your mark, and who is going, without naming the rest', async () => {
    const piranesi = anItem('Piranesi', { author: 'Susanna Clarke' });
    const kindred = anItem('Kindred', { author: 'Octavia Butler' });
    fakeMeetings([
      aMeeting({
        place: 'Chez Nadia',
        description: 'Bring a snack.',
        references: [
          { kind: 'edition', edition: piranesi.edition },
          { kind: 'edition', edition: kindred.edition },
          { kind: 'series', series: { id: 's1', name: 'Patternist' } },
        ],
        counts: { going: 1, not_going: 1, no_answer: 2 },
        going: [answerOf('Nadia', true)],
        not_going: [answerOf('Tom')],
        no_answer: [answerOf('Zoé')],
      }),
    ]);
    // After the empty one `fakeMeetings` sets.
    fakeLibrary(piranesi);
    renderApp('/meetings/m1', en);

    expect(await screen.findByRole('button', { name: 'Wishlist: Kindred' })).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Wishlist: Piranesi' })).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Patternist' })).toHaveAttribute('href', '/series/s1');
    expect(screen.getByText('Bring a snack.')).toBeVisible();
    expect(within(screen.getByRole('list', { name: 'Going' })).getByRole('listitem')).toHaveTextContent('Nadia (set by an organiser)');
    expect(within(screen.getByRole('list', { name: 'Not going' })).getByRole('listitem')).toHaveTextContent('Tom');
    expect(screen.getByText('2 haven’t answered')).toBeVisible();
    expect(screen.queryByText('Zoé')).not.toBeInTheDocument();
    expect(screen.queryByRole('navigation', { name: 'Your list' })).not.toBeInTheDocument();
  });

  it('still says who was going to a cancelled Meeting, and what you answered', async () => {
    const counts = { going: 2, not_going: 0, no_answer: 0 };
    fakeMeetings([aMeeting({ cancelled_at: inDays(0), my_answer: 'going', counts })]);
    renderApp('/meetings', en);

    expect(await screen.findByText('2 going')).toBeVisible();
    expect(screen.getByText('You had answered that you were going.')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Going' })).not.toBeInTheDocument();
  });

  it('stays readable when cancelled, with no way to answer', async () => {
    fakeMeetings([aMeeting({ cancelled_at: inDays(0), link: 'https://meet.example/club' })]);
    renderApp('/meetings/m1', en);

    expect(await screen.findByText('Cancelled')).toBeVisible();
    expect(screen.getByRole('link', { name: 'https://meet.example/club' })).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Going' })).not.toBeInTheDocument();
  });

  it('is not found when it does not exist', async () => {
    fakeMeetings([]);
    renderApp('/meetings/gone', en);

    expect(await screen.findByRole('link', { name: 'Back to home' })).toBeVisible();
  });
});
