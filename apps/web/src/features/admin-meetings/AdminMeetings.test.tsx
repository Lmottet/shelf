import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getCancelMeetingUrl,
  getClearMeetingAnswerUrl,
  getCreateMeetingUrl,
  getDeleteMeetingUrl,
  getSearchEditionsUrl,
  getSearchSeriesUrl,
  getSetMeetingAnswerUrl,
  getUpdateMeetingUrl,
} from '@shelf/contract';
import type { Meeting, MeetingChanges, NewMeeting } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { anItem } from '@/test/library';
import { aMeeting, meetingReads } from '@/test/meetings';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';
import { formatMeetingDay } from '@/utils/format';

const en = { languages: ['en'] };
const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
const dayOf = (meeting: Meeting) => formatMeetingDay(meeting.starts_at, 'en', Date.now());
const anEdition = (id: string, title: string) => ({ ...anItem(title).edition, id });
const answerOf = (name: string, isByAdmin = false) => ({ set_by_admin: isByAdmin, user: { id: name, display_name: name } });

/** An API holding Meetings, and what was sent to it. */
function fakeApi(meetings: Meeting[], { refusesAsCancelled = false } = {}) {
  const held = { meetings, sent: [] as unknown[] };
  const change = (id: string, changes: Partial<Meeting>) => {
    held.meetings = held.meetings.map((meeting) => (meeting.id === id ? { ...meeting, ...changes } : meeting));
    return held.meetings.find((meeting) => meeting.id === id);
  };
  const refuse = (id: string) => {
    change(id, { cancelled_at: inDays(0) });
    return problemResponse(aProblem(409, 'meeting_cancelled'));
  };
  const answer = (id: string, userId: string, going: boolean | null) => {
    held.sent.push({ userId, going });
    if (refusesAsCancelled) return refuse(id);
    const meeting = held.meetings.find((one) => one.id === id);
    if (!meeting) return problemResponse(aProblem(404, 'not_found'));
    const others = (list: Meeting['going']) => list.filter((one) => one.user.id !== userId);
    const lists = { going: others(meeting.going), not_going: others(meeting.not_going), no_answer: others(meeting.no_answer ?? []) };
    const where = { true: 'going', false: 'not_going', null: 'no_answer' } as const;
    lists[where[`${going}`]].push(answerOf(userId, true));
    return HttpResponse.json(change(id, lists));
  };
  const editions = [anEdition('dune', 'Dune'), anEdition('emma', 'Emma')];
  const postUrl = apiUrl(getCreateMeetingUrl());
  const meetingUrl = apiUrl(getUpdateMeetingUrl(':id'));
  const cancelUrl = apiUrl(getCancelMeetingUrl(':id'));
  const removalUrl = apiUrl(getDeleteMeetingUrl(':id'));
  const answerUrl = apiUrl(getSetMeetingAnswerUrl(':id', ':userId'));
  const clearUrl = apiUrl(getClearMeetingAnswerUrl(':id', ':userId'));
  const editionsUrl = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
  const seriesUrl = apiUrl(getSearchSeriesUrl({ q: '' }).replace(/\?.*/, ''));
  const create = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as NewMeeting;
    held.sent.push(body);
    const created = aMeeting({ id: 'new-id', starts_at: body.starts_at });
    held.meetings = [...held.meetings, created];
    return HttpResponse.json(created, { status: 201 });
  };
  const update = async ({ request, params }: { request: Request; params: { id: string } }) => {
    const body = (await request.json()) as MeetingChanges;
    held.sent.push(body);
    if (refusesAsCancelled) return refuse(params.id);
    const changed = { ...body, references: undefined };
    delete changed.references;
    return HttpResponse.json(change(params.id, changed));
  };
  const cancel = ({ params }: { params: { id: string } }) => {
    const cancelled = change(params.id, { cancelled_at: inDays(0) });
    return HttpResponse.json(cancelled);
  };
  const remove = ({ params }: { params: { id: string } }) => {
    held.meetings = held.meetings.filter((meeting) => meeting.id !== params.id);
    return new HttpResponse(null, { status: 204 });
  };
  const set = async ({ request, params }: { request: Request; params: { id: string; userId: string } }) => {
    const { going } = (await request.json()) as { going: boolean };
    return answer(params.id, params.userId, going);
  };
  const clear = ({ params }: { params: { id: string; userId: string } }) => answer(params.id, params.userId, null);
  const me = aMe({ language: 'en', role: 'admin' });
  const reads = meetingReads(() => held.meetings);
  server.use(
    meHandler(me),
    ...reads,
    http.post(postUrl, create),
    http.patch<{ id: string }>(meetingUrl, update),
    http.post<{ id: string }>(cancelUrl, cancel),
    http.delete<{ id: string }>(removalUrl, remove),
    http.put<{ id: string; userId: string }>(answerUrl, set),
    http.delete<{ id: string; userId: string }>(clearUrl, clear),
    http.get(editionsUrl, () => HttpResponse.json({ editions })),
    http.get(seriesUrl, () => HttpResponse.json([{ id: 'saga', name: 'The Saga' }])),
  );
  return held;
}

const field = (name: string) => screen.getByLabelText(name);

async function openMeeting(meeting: Meeting) {
  const app = renderApp(`/admin/meetings/${meeting.id}`, en);
  await screen.findByRole('heading', { level: 1, name: dayOf(meeting) });
  return app;
}

describe('the list of Meetings', () => {
  it('groups them with their counts, books as text', async () => {
    const soon = aMeeting({
      id: 'soon',
      starts_at: inDays(5),
      place: 'Chez Nadia',
      counts: { going: 3, not_going: 1, no_answer: 2 },
      references: [{ kind: 'edition', edition: anEdition('dune', 'Dune') }],
    });
    fakeApi([soon, aMeeting({ id: 'old', starts_at: inDays(-30), place: 'The café', cancelled_at: inDays(-40) })]);
    renderApp('/admin/meetings', en);

    const upcoming = await screen.findByRole('region', { name: 'Upcoming' });
    expect(within(upcoming).getByText('3 going')).toBeVisible();
    expect(within(upcoming).getByText('2 no answer')).toBeVisible();
    expect(within(upcoming).getByText('Dune')).toBeVisible();
    expect(within(upcoming).queryByRole('link', { name: 'Dune' })).not.toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Past' })).getByText('Cancelled')).toBeVisible();
  });

  it('says there is none, with the way to plan one', async () => {
    fakeApi([]);
    const { user, router } = renderApp('/admin/meetings', en);

    await screen.findByText('No meeting yet.');
    await user.click(screen.getByRole('link', { name: 'New meeting' }));

    expect(router.state.location.pathname).toBe('/admin/meetings/new');
  });

  it('stays beside the Meeting opened from it', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const { user, router } = renderApp('/admin/meetings', en);

    await user.click(await screen.findByRole('link', { name: dayOf(soon) }));

    expect(await screen.findByRole('navigation', { name: 'Your list' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(`/admin/meetings/${soon.id}`);
  });
});

describe('a new Meeting', () => {
  it('is sent in Paris time, with its books in order, and then shows its page', async () => {
    const held = fakeApi([]);
    const { user, router } = renderApp('/admin/meetings/new', en);

    await user.type(await screen.findByLabelText('Date'), '2099-07-14');
    await user.type(field('Start time'), '19:00');
    await user.type(field('End time (optional)'), '01:00');
    await user.type(field('End date, if another day'), '2099-07-15');
    await user.type(field('Place (optional)'), '  Chez Nadia ');
    const books = field('Books and series');
    await user.type(books, 'du');
    await user.click(await screen.findByRole('button', { name: /Dune/ }));
    await user.type(books, 'sa');
    await user.click(await screen.findByRole('button', { name: /The Saga/ }));
    await user.click(screen.getByRole('button', { name: 'Move The Saga up' }));
    expect(screen.getByText('Saving tells the group.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/meetings/new-id');
    });
    expect(held.sent).toEqual([
      {
        starts_at: '2099-07-14T17:00:00.000Z',
        ends_at: '2099-07-14T23:00:00.000Z',
        place: 'Chez Nadia',
        link: null,
        description: null,
        references: [
          { kind: 'series', id: 'saga' },
          { kind: 'edition', id: 'dune' },
        ],
      },
    ]);
  });

  it('says what is wrong under the fields, and sends nothing', async () => {
    const held = fakeApi([]);
    const { user } = renderApp('/admin/meetings/new', en);

    await user.click(await screen.findByRole('button', { name: 'Save' }));
    expect(await screen.findByText('Pick a date.')).toBeVisible();
    expect(screen.getByText('Give a start time.')).toBeVisible();

    await user.type(field('Date'), '2099-07-14');
    await user.type(field('Start time'), '19:00');
    await user.type(field('End time (optional)'), '18:00');
    await user.type(field('Link (optional)'), 'example.com');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('The end must be after the start.')).toBeVisible();
    expect(screen.getByText('This needs to be a web address starting with http:// or https://.')).toBeVisible();
    expect(held.sent).toEqual([]);
  });

  it('says nobody is told of a start in the past', async () => {
    fakeApi([]);
    const { user } = renderApp('/admin/meetings/new', en);

    await user.type(await screen.findByLabelText('Date'), '2020-01-14');
    await user.type(field('Start time'), '19:00');

    expect(screen.getByText('This start is in the past: nobody is told.')).toBeVisible();
  });

  it('asks before what was typed is left', async () => {
    fakeApi([]);
    const { user, router } = renderApp('/admin/meetings/new', en);

    await user.type(await screen.findByLabelText('Place (optional)'), 'Here');
    await user.click(within(screen.getByRole('navigation', { name: 'Navigation' })).getByRole('link', { name: 'Members' }));

    expect(await screen.findByRole('alertdialog')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/meetings/new');
  });
});

describe('a saved Meeting', () => {
  it('sends only what was changed, a cleared field as null', async () => {
    const soon = aMeeting({ starts_at: '2099-01-14T18:00:00Z', place: 'Chez Nadia', description: 'Bring cake.' });
    const held = fakeApi([soon]);
    const { user } = await openMeeting(soon);

    expect(field('Start time')).toHaveValue('19:00');
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    await user.clear(field('Place (optional)'));
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('Saved.')).toBeVisible();
    expect(held.sent).toEqual([{ place: null }]);
  });

  it('records Answers at once, without losing what is being typed', async () => {
    const soon = aMeeting({
      starts_at: inDays(5),
      counts: { going: 0, not_going: 0, no_answer: 2 },
      no_answer: [answerOf('Zoé'), answerOf('Ada')],
    });
    const held = fakeApi([soon]);
    const { user } = await openMeeting(soon);
    await user.type(field('Place (optional)'), 'Here');

    const ada = screen.getByRole('group', { name: 'Ada' });
    await user.click(within(ada).getByRole('button', { name: 'Going' }));

    expect(await screen.findByText('(set by an admin)')).toBeVisible();
    expect(within(ada).getByRole('button', { name: 'Going' })).toHaveAttribute('aria-pressed', 'true');
    // By name, where they were.
    const rows = within(screen.getByRole('region', { name: 'Answers' })).getAllByRole('listitem');
    expect(rows.map((row) => row.querySelector('span')?.textContent)).toEqual(['Ada', 'Zoé']);
    expect(field('Place (optional)')).toHaveValue('Here');

    await user.click(within(ada).getByRole('button', { name: 'No answer' }));
    await waitFor(() => {
      expect(held.sent).toEqual([
        { userId: 'Ada', going: true },
        { userId: 'Ada', going: null },
      ]);
    });
  });

  it('turns read-only, and says why, when it was cancelled meanwhile', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon], { refusesAsCancelled: true });
    const { user } = await openMeeting(soon);

    await user.type(field('Place (optional)'), 'Here');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('This meeting is cancelled.');
    expect(screen.queryByRole('button', { name: 'Save' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Delete' })).toBeEnabled();
  });

  it('is cancelled once confirmed, and then only deleted', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const { user } = await openMeeting(soon);

    await user.click(screen.getByRole('button', { name: 'Cancel the meeting' }));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent('people are told');
    await user.click(within(dialog).getByRole('button', { name: 'Cancel the meeting' }));

    expect(await screen.findByText('Cancelled')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Save' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Cancel the meeting' })).not.toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('is deleted once confirmed, back to the list', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const { user, router } = await openMeeting(soon);

    await user.click(screen.getByRole('button', { name: 'Delete' }));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent('cancel it instead');
    await user.click(within(dialog).getByRole('button', { name: 'Delete it' }));

    expect(await screen.findByText('No meeting yet.')).toBeVisible();
    expect(router.state.location.pathname).toBe('/admin/meetings');
  });

  it('that was cancelled here does not say it was cancelled meanwhile when its deletion fails', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const failingUrl = apiUrl(getDeleteMeetingUrl(':id'));
    server.use(http.delete(failingUrl, () => problemResponse(aProblem(500, 'internal'))));
    const { user } = await openMeeting(soon);

    await user.click(screen.getByRole('button', { name: 'Cancel the meeting' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Cancel the meeting' }));
    await screen.findByText('Cancelled');
    await user.click(screen.getByRole('button', { name: 'Delete' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Delete it' }));

    expect(await screen.findByRole('alert')).not.toHaveTextContent('This meeting is cancelled.');
    expect(screen.getAllByRole('alert')).toHaveLength(1);
  });

  it('finds, on return to the tab, a book added in another one', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const found = { editions: [] as ReturnType<typeof anEdition>[] };
    const searchUrl = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
    server.use(http.get(searchUrl, () => HttpResponse.json(found)));
    const seriesUrl = apiUrl(getSearchSeriesUrl({ q: '' }).replace(/\?.*/, ''));
    server.use(http.get(seriesUrl, () => HttpResponse.json([])));
    const { user } = await openMeeting(soon);
    await user.type(field('Books and series'), 'dune');
    await screen.findByText('Nothing found.');

    found.editions = [anEdition('dune', 'Dune')];
    globalThis.dispatchEvent(new Event('visibilitychange'));

    expect(await screen.findByRole('button', { name: /Dune/ })).toBeVisible();
  });

  it('says there are more books than the search shows', async () => {
    const soon = aMeeting({ starts_at: inDays(5) });
    fakeApi([soon]);
    const editions = [1, 2, 3, 4, 5, 6, 7].map((tome) => anEdition(`dune-${String(tome)}`, `Dune ${String(tome)}`));
    const searchUrl = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
    server.use(http.get(searchUrl, () => HttpResponse.json({ editions })));
    const seriesUrl = apiUrl(getSearchSeriesUrl({ q: '' }).replace(/\?.*/, ''));
    server.use(http.get(seriesUrl, () => HttpResponse.json([])));
    const { user } = await openMeeting(soon);
    await user.type(field('Books and series'), 'dune');

    expect(await screen.findByText('There are more: type more to narrow them down.')).toBeVisible();
  });

  it('that is gone says so', async () => {
    fakeApi([]);
    renderApp('/admin/meetings/gone', en);

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
  });
});
