import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import { getGetOwnLibraryStatsUrl, getListOwnFinishedReadingsUrl, getRemoveReadingGoalUrl, getSetReadingGoalUrl } from '@shelf/contract';
import type { FinishedReading, LibraryStats } from '@shelf/contract/model';

import { today } from '@/domain/library-item/item';
import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { badgesHandler, noStats } from '@/test/home';
import { anItem } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const year = Number(today().slice(0, 4));
const statsUrl = apiUrl(getGetOwnLibraryStatsUrl());
const finishedUrl = apiUrl(getListOwnFinishedReadingsUrl());
const goalUrl = apiUrl(getSetReadingGoalUrl(year));
const goalRemovalUrl = apiUrl(getRemoveReadingGoalUrl(year));
const refused = () => problemResponse(aProblem(422, 'validation'));
const broken = () => problemResponse(aProblem(500, 'internal'));

/** A year in which only March has anything. */
const aMonth = (month: number) => ({ month, books_finished: month === 3 ? 2 : 0, pages_read: month === 3 ? 640 : 0 });
const months = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12].map((month) => aMonth(month));

function aFinished(title: string, { on, rating = null }: { on: string | null; rating?: number | null }): FinishedReading {
  const item = anItem(title);
  return { edition: item.edition, library_item_id: item.id, reading_id: `${title}-${on}`, finished_on: on, rating };
}

/** The year asked for, or `all`. */
const asked = (request: Request) => new URL(request.url).searchParams.get('year') ?? 'all';

/** Serves the figures and the books of each year, and keeps the goal that is set. */
function fakeStats({ stats = {}, finished = {} }: { stats?: Partial<LibraryStats>; finished?: Record<string, FinishedReading[]> } = {}) {
  const held = { goal: stats.goal ?? null };
  const figures = (request: Request) => {
    const byMonth = asked(request) === 'all' ? null : months;
    return HttpResponse.json({ ...noStats, months: byMonth, ...stats, goal: held.goal });
  };
  const books = (request: Request) => HttpResponse.json(finished[asked(request)] ?? []);
  const me = aMe({ language: 'en' });
  server.use(
    http.get(statsUrl, ({ request }) => figures(request)),
    http.get(finishedUrl, ({ request }) => books(request)),
    badgesHandler(),
    meHandler(me),
  );
  return held;
}

const some: Partial<LibraryStats> = { books_finished: 2, pages_read: 640, active_years: [year - 1, year] };
const headings = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);

beforeEach(() => {
  localStorage.clear();
});

describe('Stats', () => {
  it('says the chapters read and time listened as part of the pages, and what has no Length', async () => {
    fakeStats({
      stats: { ...some, chapters_read: 12, minutes_listened: 2045, finished_without_chapter_count: 1, finished_without_duration: 2 },
    });
    renderApp('/stats', en);

    expect(
      await screen.findByText('12 chapters read and 34 h 05 listened. Where a book has a page count, this is already in the pages.'),
    ).toBeVisible();
    expect(screen.getByText('1 finished ebook has no chapter count: its chapters may not all be counted.')).toBeVisible();
    expect(screen.getByText('2 finished audiobooks have no duration: their listening may not all be counted.')).toBeVisible();
    expect(screen.queryByRole('button', { name: /listened/ })).not.toBeInTheDocument();
  });

  it('shows the figures when chapters are all there is, and says nothing of pages', async () => {
    fakeStats({ stats: { chapters_read: 1, active_years: [year] } });
    renderApp('/stats', en);

    expect(await screen.findByText('1 chapter read.')).toBeVisible();
    expect(screen.queryByText(/listened/)).not.toBeInTheDocument();
  });

  it('shows the current year: figures, months and the books finished, newest month first', async () => {
    fakeStats({
      stats: { ...some, finished_without_page_count: 1 },
      finished: { [year]: [aFinished('Piranesi', { on: `${year}-03-09`, rating: 5 }), aFinished('Kindred', { on: `${year}-02-01` })] },
    });
    const { user } = renderApp('/stats', en);

    expect(await screen.findByRole('link', { name: 'Piranesi' })).toBeVisible();
    expect(headings()).toEqual(['March', 'February']);
    expect(screen.getByRole('img', { name: 'Your rating: 5 out of 5' })).toBeVisible();
    expect(screen.getByText('1 book has no page count and is left out.')).toBeVisible();
    expect(screen.getByText('March: 2 books')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /pages read/ }));
    expect(screen.getByText('March: 640 pages')).toBeInTheDocument();
  });

  it('puts the year in the address, and all time has no goal and no chart, with undated books last', async () => {
    fakeStats({ stats: some, finished: { all: [aFinished('Undated', { on: null }), aFinished('Piranesi', { on: `${year - 1}-05-02` })] } });
    const { user, router } = renderApp('/stats', en);

    await user.selectOptions(await screen.findByRole('combobox', { name: 'Year' }), 'All time');

    await waitFor(() => {
      expect(router.state.location.search).toEqual({ year: 'all' });
    });
    expect(await screen.findByRole('heading', { name: 'No date' })).toBeVisible();
    expect(headings()).toEqual([String(year - 1), 'No date']);
    expect(screen.queryByRole('list', { name: 'Books finished by month' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Set a goal' })).not.toBeInTheDocument();
  });

  it('takes a year that is not one as the current year', async () => {
    fakeStats({ stats: some });
    renderApp('/stats?year=soon', en);
    expect(await screen.findByRole('combobox', { name: 'Year' })).toHaveValue(String(year));
  });

  it.each([year + 1, 1234])('takes %i, which no one read in, as the current year', async (impossible) => {
    fakeStats({ stats: some });
    renderApp(`/stats?year=${String(impossible)}`, en);

    expect(await screen.findByRole('combobox', { name: 'Year' })).toHaveValue(String(year));
  });

  it('invites to finish a first book, and hides every empty part', async () => {
    fakeStats();
    renderApp('/stats', en);

    expect(await screen.findByText('The books you finish will gather here.')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Set a goal' })).toBeVisible();
    for (const name of ['Streak', 'Badges', 'How you read']) expect(screen.queryByRole('heading', { name })).not.toBeInTheDocument();
  });

  it('says only that another year has nothing finished', async () => {
    fakeStats({ stats: some, finished: { all: [aFinished('Piranesi', { on: `${year}-03-09` })] } });
    renderApp(`/stats?year=${year - 1}`, en);
    expect(await screen.findByText(`No book finished in ${year - 1}.`)).toBeVisible();
    expect(screen.getByRole('button', { name: `Add a goal for ${year - 1}` })).toBeVisible();
  });

  it('shows the Streak, the Badges it has a name for, and how you read', async () => {
    fakeStats({
      stats: {
        ...some,
        average_rating: 4.2,
        loans_given: 1,
        formats: [
          { format: 'physical', books_finished: 1 },
          { format: 'ebook', books_finished: 1 },
          { format: 'audio', books_finished: 0 },
        ],
      },
    });
    server.use(
      badgesHandler({
        streak: { current: 0, longest: 41 },
        badges: [
          { key: 'books_finished_1', earned_on: today() },
          { key: 'unknown' as 'long_book', earned_on: today() },
        ],
      }),
    );
    renderApp('/stats', en);

    expect(await screen.findByText('First book finished')).toBeVisible();
    expect(screen.getByText('New badge.')).toBeVisible();
    expect(screen.getByText('Longest: 41 days')).toBeVisible();
    expect(screen.queryByText(/in a row/)).not.toBeInTheDocument();
    expect(screen.getByRole('list', { name: 'Books finished by format' })).toHaveTextContent('Print 1Ebook 1');
    expect(screen.getByText('Average rating: 4.2 out of 5')).toBeVisible();
    expect(screen.getByText('1 loan to members')).toBeVisible();
  });

  it('sets a goal, saying a refused target under the field', async () => {
    const held = fakeStats({ stats: some });
    const sent: unknown[] = [];
    server.use(
      http.put(goalUrl, async ({ request }) => {
        const body = (await request.json()) as { unit: 'books'; target: number };
        sent.push(body);
        if (body.target === 13) return refused();
        held.goal = { ...body, progress: 2, reached_on: null };
        return HttpResponse.json({ ...body, year });
      }),
    );
    const { user } = renderApp('/stats', en);

    await user.click(await screen.findByRole('button', { name: 'Set a goal' }));
    const dialog = screen.getByRole('dialog');
    const target = within(dialog).getByRole('spinbutton', { name: 'Target' });
    await user.type(target, '0');
    await user.click(within(dialog).getByRole('button', { name: 'Save' }));
    expect(await within(dialog).findByText('Enter a whole number from 1 to 10000.')).toBeVisible();
    expect(sent).toEqual([]);

    await user.clear(target);
    await user.type(target, '13');
    await user.click(within(dialog).getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(target).toHaveAttribute('aria-invalid', 'true');
    });

    await user.clear(target);
    await user.type(target, '30');
    await user.click(within(dialog).getByRole('button', { name: 'Save' }));
    expect(await screen.findByText('2 of 30')).toBeVisible();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Edit' })).toHaveFocus();
  });

  it('removes a goal without asking, and says a reached one once', async () => {
    const held = fakeStats({ stats: { ...some, goal: { unit: 'books', target: 2, progress: 2, reached_on: today() } } });
    server.use(
      http.delete(goalRemovalUrl, () => {
        held.goal = null;
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/stats', en);

    expect(await screen.findByText('Goal reached.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Edit' }));
    await user.click(screen.getByRole('button', { name: 'Remove goal' }));
    expect(await screen.findByRole('button', { name: 'Set a goal' })).toHaveFocus();
  });

  it('keeps the rest of the page when the books cannot be read', async () => {
    fakeStats({ stats: some });
    server.use(http.get(finishedUrl, broken));
    renderApp('/stats', en);

    expect(await screen.findByRole('button', { name: 'Try again' }, { timeout: 5000 })).toBeVisible();
    expect(screen.getByRole('button', { name: /books finished/ })).toBeVisible();
  });
});
