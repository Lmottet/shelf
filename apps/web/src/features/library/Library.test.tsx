import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  getCreateReadingUrl,
  getFillEditionLengthUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getGetRunningSittingUrl,
  getListLibraryItemsUrl,
  getRemoveLibraryItemUrl,
  getStartSittingUrl,
  getStopSittingUrl,
  getUpdateLibraryItemUrl,
  getUpdateReadingUrl,
} from '@shelf/contract';

import { aHold, apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, aQuote, aReading, fakeLibrary, quotesAndLoans } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

/** Finishes Kindred from the menu under its cover. */
async function finish(user: ReturnType<typeof renderApp>['user']) {
  await user.click(await screen.findByRole('button', { name: 'More actions: Kindred' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Finish' }));
}

const titles = () => screen.getAllByRole('listitem').map((li) => within(li).getAllByRole('link')[0]?.textContent);

/** Loads a cover, leaves the page and comes back: the slot it then has. */
async function coverSeenAgain(url: string) {
  const book = anItem('Kindred');
  fakeLibrary({ ...book, edition: { ...book.edition, cover_url: url } });
  const { user } = renderApp('/library', en);
  await screen.findByRole('heading', { level: 2, name: 'Kindred' });
  fireEvent.load(document.querySelector('[data-slot="cover"] img') ?? document.body);

  await user.click(screen.getByRole('link', { name: 'Wishlist' }));
  await waitFor(() => {
    expect(screen.queryByRole('heading', { level: 2, name: 'Kindred' })).not.toBeInTheDocument();
  });
  await user.click(screen.getByRole('link', { name: 'Books' }));
  await screen.findByRole('heading', { level: 2, name: 'Kindred' });
  return document.querySelector('[data-slot="cover"]');
}

describe('My library', () => {
  it('lists owned and borrowed books, newest first, with their count', async () => {
    fakeLibrary(
      anItem('Kindred', { ownership: 'borrowed' }),
      anItem('Piranesi', { lent: true, rating: 5 }),
      anItem('Wished', { ownership: 'wishlist' }),
    );
    renderApp('/library', en);

    expect(await screen.findByText('2 books')).toBeVisible();
    expect(titles()).toEqual(['Piranesi', 'Kindred']);
    expect(screen.getByText('Borrowed')).toBeVisible();
    expect(screen.getByText('Lent')).toBeVisible();
    expect(screen.getByRole('img', { name: 'Your rating: 5 out of 5' })).toBeVisible();
  });

  it('invites to add a first book', async () => {
    fakeLibrary();
    renderApp('/library', en);
    expect(await screen.findByText('Your shelves are waiting for their first book.')).toBeVisible();
    expect(screen.getAllByRole('link', { name: 'Add a book' }).length).toBeGreaterThan(0);
  });

  it('searches as you type, keeps it in the address, and offers to clear when nothing matches', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi'));
    const { user, router } = renderApp('/library', en);

    await user.type(await screen.findByRole('searchbox'), 'pira');
    expect(await screen.findByText('1 of 2')).toBeVisible();
    expect(router.state.location.search).toEqual({ q: 'pira' });

    await user.type(screen.getByRole('searchbox'), 'zzz');
    expect(await screen.findByText('No book matches.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Clear all' }));
    expect(await screen.findByText('2 books')).toBeVisible();
  });

  it('remembers the sort picked, and lets the address win', async () => {
    fakeLibrary(anItem('Beloved'), anItem('Atonement'));
    const first = renderApp('/library', en);
    await first.user.click(await screen.findByRole('button', { name: /Recently added/ }));
    await first.user.click(await screen.findByRole('menuitemradio', { name: 'Title' }));
    await waitFor(() => {
      expect(titles()).toEqual(['Atonement', 'Beloved']);
    });
    first.unmount();

    fakeLibrary(anItem('Beloved'), anItem('Atonement'));
    const second = renderApp('/library', en);
    expect(await screen.findByRole('button', { name: /Title/ })).toBeVisible();
    second.unmount();

    fakeLibrary(anItem('Beloved'), anItem('Atonement'));
    renderApp('/library?sort=added', en);
    expect(await screen.findByRole('button', { name: /Recently added/ })).toBeVisible();
  });

  it('filters by Reading status and lists the filter in use', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi', { finished: '2026-05-01' }));
    const { user } = renderApp('/library', en);
    await user.click(await screen.findByRole('button', { name: 'Reading status' }));
    await user.click(await screen.findByRole('menuitemcheckbox', { name: 'Finished' }));
    await user.keyboard('{Escape}');
    expect(titles()).toEqual(['Piranesi']);
    await user.click(screen.getByRole('button', { name: 'Remove the Finished filter' }));
    expect(await screen.findByText('2 books')).toBeVisible();
  });

  it('starts a book in one press and keeps it there though it no longer matches', async () => {
    const book = anItem('Kindred');
    const held = fakeLibrary(book);
    let sent: unknown;
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, async ({ request }) => {
        sent = await request.json();
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    const { user } = renderApp('/library?status=%5B%22not_started%22%5D', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));

    expect(await screen.findByRole('button', { name: 'Start timer: Kindred' })).toBeVisible();
    expect(sent).toEqual({ started_on: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) as string });
  });

  it('starts a book of unknown Length at once, then offers to add it', async () => {
    const book = anItem('Kindred', { pages: null });
    const held = fakeLibrary(book);
    let started: unknown;
    let sent: unknown;
    const fillUrl = apiUrl(getFillEditionLengthUrl(book.edition.id));
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, async ({ request }) => {
        started = await request.json();
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
      http.post(fillUrl, async ({ request }) => {
        sent = await request.json();
        return HttpResponse.json({ ...book.edition, page_count: 264 });
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Add the page count' }));
    const pages = await screen.findByLabelText('Page count');
    expect(pages).toHaveFocus();
    await user.type(pages, '264');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(sent).toEqual({ page_count: 264 });
    });
    expect(started).not.toHaveProperty('length');
  });

  it.each([
    ['page', 'physical', 120, 40, 'p. 120 of 300 · 40%'],
    ['chapter', 'ebook', 3, null, 'chapter 3'],
    ['remaining_minutes', 'audio', 125, null, '2 h 05 left'],
    ['remaining_minutes', 'audio', 45, null, '45 min left'],
  ] as const)('says where a book being read stands, by %s', async (unit, format, position, percent, said) => {
    const book = anItem('Kindred', { reading: true, format });
    fakeLibrary({ ...book, progress: { on: '2026-01-02', unit, position, percent } });
    renderApp('/library', en);

    expect(await screen.findByText(said)).toBeVisible();
  });

  it('refuses a Length past what the field takes, naming the maximum', async () => {
    const book = anItem('Kindred', { pages: null });
    const held = fakeLibrary(book);
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, () => {
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Add the page count' }));
    await user.type(await screen.findByLabelText('Page count'), '100001');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('A whole number from 0 to 100000.')).toBeVisible();
  });

  it('sends the Length of an audiobook in minutes', async () => {
    const book = anItem('Kindred', { format: 'audio' });
    const held = fakeLibrary(book);
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, () => {
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    let sent: unknown;
    const fillUrl = apiUrl(getFillEditionLengthUrl(book.edition.id));
    server.use(
      http.post(fillUrl, async ({ request }) => {
        sent = await request.json();
        return HttpResponse.json(book.edition);
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Add the duration' }));
    await user.type(await screen.findByLabelText('Hours'), '11');
    await user.type(screen.getByLabelText('Minutes'), '5');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(sent).toEqual({ duration_minutes: 665 });
    });
  });

  it('finishes a book, then offers the rating', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    let rated: unknown;
    const finishUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      http.patch(finishUrl, () => {
        held.items = [{ ...book, reading_status: 'finished' }];
        return HttpResponse.json(aReading(book, { outcome: 'finished' }));
      }),
      http.patch(itemUrl, async ({ request }) => {
        rated = await request.json();
        held.items = [{ ...book, reading_status: 'finished', rating: 4 }];
        return HttpResponse.json(held.items[0]);
      }),
    );
    const { user } = renderApp('/library', en);

    await finish(user);
    await user.click(await screen.findByRole('button', { name: '4 stars' }));

    expect(await screen.findByRole('button', { name: '4 stars', pressed: true })).toBeVisible();
    expect(screen.queryByRole('img', { name: /Your rating/ })).not.toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByText('Finished. Rate it?')).not.toBeInTheDocument();
    });
    expect(rated).toEqual({ rating: 4 });
  });

  it('takes a Finish back', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    const sent: unknown[] = [];
    const finishUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(finishUrl, async ({ request }) => {
        const change = (await request.json()) as { finished_on: string | null };
        sent.push(change);
        const isBack = change.finished_on === null;
        held.items = [isBack ? book : { ...book, reading_status: 'finished', current_reading: { id: `${book.id}-r` } }];
        return HttpResponse.json(aReading(book, isBack ? {} : { outcome: 'finished' }));
      }),
    );
    const { user } = renderApp('/library', en);

    await finish(user);
    await user.click(await screen.findByRole('button', { name: 'Undo: Kindred' }));

    expect(await screen.findByRole('button', { name: 'Start timer: Kindred' })).toBeVisible();
    expect(sent.at(-1)).toEqual({ finished_on: null });
    expect(screen.queryByText('Finished. Rate it?')).not.toBeInTheDocument();
  });

  it('abandons a book from its menu, and logs progress from there', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    let sent: unknown;
    const finishUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(finishUrl, async ({ request }) => {
        sent = await request.json();
        held.items = [{ ...book, reading_status: 'abandoned', current_reading: { id: `${book.id}-r` } }];
        return HttpResponse.json(aReading(book, { outcome: 'abandoned' }));
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'More actions: Kindred' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Log where I am' }));
    expect(await screen.findByRole('textbox', { name: 'Page' })).toBeVisible();
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('button', { name: 'More actions: Kindred' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Abandon reading' }));

    expect(await screen.findByText('Abandoned.')).toBeVisible();
    expect(sent).toMatchObject({ outcome: 'abandoned' });
    expect(screen.getByRole('button', { name: 'Undo: Kindred' })).toBeVisible();
  });

  it('saves two quick ratings one after the other', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    const first = aHold();
    const sent: number[] = [];
    const finishUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      http.patch(finishUrl, () => {
        held.items = [{ ...book, reading_status: 'finished' }];
        return HttpResponse.json(aReading(book, { outcome: 'finished' }));
      }),
      http.patch(itemUrl, async ({ request }) => {
        const { rating } = (await request.json()) as { rating: number };
        sent.push(rating);
        if (sent.length === 1) await first.released;
        held.items = [{ ...book, reading_status: 'finished', rating }];
        return HttpResponse.json(held.items[0]);
      }),
    );
    const { user } = renderApp('/library', en);
    await finish(user);

    await user.click(await screen.findByRole('button', { name: '3 stars' }));
    await user.click(screen.getByRole('button', { name: '5 stars' }));
    await screen.findByRole('button', { name: '5 stars', pressed: true });
    // Time for a second request to leave, were it going to.
    await delay(50);
    expect(sent).toEqual([3]);
    first.release();

    await waitFor(() => {
      expect(sent).toEqual([3, 5]);
    });
  });

  it('says why a start failed, beside the button', async () => {
    const book = anItem('Kindred');
    fakeLibrary(book);
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(http.post(startUrl, () => problemResponse(aProblem(404, 'not_found'))));
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));

    expect(await screen.findByRole('alert')).toBeVisible();
    expect(screen.getByRole('button', { name: 'Start Kindred' })).toBeEnabled();
  });

  it('keeps the list beside a book opened from it, not beside one opened by its address', async () => {
    const book = anItem('Kindred');
    fakeLibrary(book, anItem('Piranesi'));
    const { user, router } = renderApp('/library?q=i', en);

    await user.click(await screen.findByRole('link', { name: 'Kindred' }));
    const list = await screen.findByRole('navigation', { name: 'Your list' });
    expect(within(list).getAllByRole('link')).toHaveLength(2);
    expect(list).toHaveTextContent('2 of 2 · “i”');
    const places = screen.getByRole('navigation', { name: 'Navigation' });
    expect(within(places).getByRole('link', { name: 'My library' })).toHaveAttribute('aria-current', 'true');

    await user.click(within(list).getByRole('link', { name: /Piranesi/ }));
    await user.click(screen.getByRole('button', { name: /Back to the list/ }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/library');
    });
    expect(router.state.location.search).toEqual({ q: 'i' });
  });

  it('clears the search along with the filters, and leaves focus in the search field', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi', { finished: '2026-01-01' }));
    const { user, router } = renderApp('/library?q=pira&status=finished', en);

    const clearAll = await screen.findByRole('button', { name: 'Clear all' });
    clearAll.focus();
    await user.keyboard('{Enter}');

    expect(await screen.findByText('2 books')).toBeVisible();
    expect(router.state.location.search).toEqual({});
    expect(screen.getByRole('searchbox')).toHaveValue('');
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  it('offers one way to clear when nothing matches', async () => {
    fakeLibrary(anItem('Kindred'));
    renderApp('/library?q=zzz&status=finished', en);

    expect(await screen.findByRole('button', { name: 'Clear all' })).toBeVisible();
    expect(screen.getAllByRole('button', { name: 'Clear all' })).toHaveLength(1);
  });

  it('gives focus back to the book you opened when you return', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi'));
    const { user, router } = renderApp('/library', en);

    await user.click(await screen.findByRole('link', { name: 'Kindred' }));
    await user.click(await screen.findByRole('button', { name: /Back to the list/ }));

    await waitFor(() => {
      expect(screen.getByRole('link', { name: 'Kindred' })).toHaveFocus();
    });
    expect(router.state.location.pathname).toBe('/library');
  });

  it('names the page in the document title, tab by tab', async () => {
    fakeLibrary(anItem('Kindred'));
    const { user } = renderApp('/library', en);

    await waitFor(() => {
      expect(document.title).toBe('My library · Hexbound');
    });
    await user.click(screen.getByRole('link', { name: 'Wishlist' }));
    await waitFor(() => {
      expect(document.title).toBe('Wishlist · My library · Hexbound');
    });
  });

  it('heads each book, and names it while its cover loads', async () => {
    const book = anItem('Kindred');
    fakeLibrary({ ...book, edition: { ...book.edition, cover_url: 'http://covers.test/kindred.jpg' } });
    renderApp('/library', en);

    expect(await screen.findByRole('heading', { level: 2, name: 'Kindred' })).toBeVisible();
    const cover = document.querySelector('[data-slot="cover"]');
    expect(cover).toHaveTextContent('Kindred');
    const image = cover?.querySelector('img');
    expect(image).toBeInTheDocument();
    fireEvent.load(image ?? document.body);
    expect(cover?.textContent).toBe('');
  });

  it('shows a cover the browser still has at once, with no placeholder again', async () => {
    vi.spyOn(HTMLImageElement.prototype, 'complete', 'get').mockReturnValue(true);
    vi.spyOn(HTMLImageElement.prototype, 'naturalWidth', 'get').mockReturnValue(304);
    const cover = await coverSeenAgain('http://covers.test/kept.jpg');

    expect(cover?.textContent).toBe('');
    expect(cover?.querySelector('img')).toHaveAttribute('loading', 'eager');
  });

  it('puts the placeholder back under a cover the browser has to fetch again', async () => {
    // jsdom fetches no image, so this one is never at hand.
    const cover = await coverSeenAgain('http://covers.test/dropped.jpg');
    expect(cover).toHaveTextContent('Kindred');

    fireEvent.load(cover?.querySelector('img') ?? document.body);
    expect(cover?.textContent).toBe('');
  });

  it('says the format only when it is not paper', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi', { format: 'ebook' }));
    renderApp('/library', en);

    expect(await screen.findByText('Ebook')).toBeVisible();
    expect(screen.queryByText('Paper')).not.toBeInTheDocument();
  });

  it('counts each choice within the other filters, and says reading only once', async () => {
    fakeLibrary(anItem('Kindred', { reading: true }), anItem('Piranesi'), anItem('Dune', { format: 'ebook' }));
    const { user } = renderApp('/library?format=ebook', en);

    await user.click(await screen.findByRole('button', { name: 'Reading status' }));
    expect(await screen.findByRole('menuitemcheckbox', { name: 'Not started' })).toHaveTextContent('1');
    expect(screen.getByRole('menuitemcheckbox', { name: 'Reading' })).toHaveTextContent('0');
    await user.keyboard('{Escape}');

    await user.click(screen.getByRole('button', { name: 'Remove the Ebook filter' }));
    await user.click(screen.getByRole('button', { name: 'Reading' }));
    expect(await screen.findByText('1 of 3')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Remove the Reading filter' })).not.toBeInTheDocument();
  });

  it('brings the first results up when the list is narrowed from further down', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi'));
    const scrollBy = vi.spyOn(globalThis, 'scrollBy').mockImplementation(() => undefined);
    const { user } = renderApp('/library', en);

    const search = await screen.findByRole('searchbox');
    // jsdom lays nothing out: the results start 500 px above the toolbar's end.
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      return new DOMRect(0, this.querySelector('ul') ? -500 : 0, 0, 0);
    });
    await user.type(search, 'p');

    await waitFor(() => {
      expect(scrollBy).toHaveBeenCalledWith(0, -500);
    });
  });

  it('shows only the books being read in one press', async () => {
    fakeLibrary(anItem('Kindred', { reading: true }), anItem('Piranesi'));
    const { user, router } = renderApp('/library', en);

    const reading = await screen.findByRole('button', { name: 'Reading' });
    await user.click(reading);
    expect(await screen.findByText('1 of 2')).toBeVisible();
    expect(router.state.location.search).toEqual({ status: ['reading'] });

    await user.click(screen.getByRole('button', { name: 'Reading', pressed: true }));
    expect(await screen.findByText('2 books')).toBeVisible();
  });

  it('keeps what was typed when adding a Length fails', async () => {
    const book = anItem('Kindred', { pages: null });
    const held = fakeLibrary(book);
    const fillUrl = apiUrl(getFillEditionLengthUrl(book.edition.id));
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, () => {
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
      http.post(fillUrl, () => problemResponse(aProblem(404, 'not_found'))),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Add the page count' }));
    await user.type(await screen.findByLabelText('Page count'), '264');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));

    expect(await within(screen.getByRole('dialog')).findByRole('alert')).toBeVisible();
    expect(screen.getByLabelText('Page count')).toHaveValue(264);
  });

  it('shows a start that was saved though the list cannot be read again', async () => {
    const book = anItem('Kindred');
    fakeLibrary(book);
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    const listUrl = apiUrl(getListLibraryItemsUrl());
    server.use(
      http.post(startUrl, () => {
        server.use(http.get(listUrl, () => problemResponse(aProblem(404, 'not_found'))));
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));

    expect(await screen.findByRole('button', { name: 'Start timer: Kindred' })).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Start Kindred' })).not.toBeInTheDocument();
  });

  it('takes a single filter value from the address', async () => {
    fakeLibrary(anItem('Kindred'), anItem('Piranesi', { finished: '2026-05-01' }));
    renderApp('/library?status=finished', en);

    expect(await screen.findByText('1 of 2')).toBeVisible();
    expect(titles()).toEqual(['Piranesi']);
  });

  it('says a book is finished, rated or not', async () => {
    const book = anItem('Kindred', { reading: true, rating: 3 });
    const held = fakeLibrary(book);
    const finishUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(finishUrl, () => {
        held.items = [{ ...book, reading_status: 'finished' }];
        return HttpResponse.json(aReading(book, { outcome: 'finished' }));
      }),
    );
    const { user } = renderApp('/library', en);

    await finish(user);

    expect(await screen.findByText('Finished.')).toBeVisible();
  });

  it('lets a book changed elsewhere go, keeping the one you just started', async () => {
    const kept = anItem('Kindred');
    const other = anItem('Piranesi');
    const held = fakeLibrary(kept, other);
    const startUrl = apiUrl(getCreateReadingUrl(kept.id));
    server.use(
      http.post(startUrl, () => {
        held.items = [
          { ...kept, reading_status: 'reading', current_reading: { id: 'r1' } },
          { ...other, reading_status: 'reading', current_reading: { id: 'r2' } },
        ];
        return HttpResponse.json(aReading(kept), { status: 201 });
      }),
    );
    const { user } = renderApp('/library?status=not_started', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));

    await waitFor(() => {
      expect(titles()).toEqual(['Kindred']);
    });
    expect(screen.getByRole('link', { name: 'Kindred' })).toHaveFocus();
  });

  it('cannot start a book twice while the start is being saved', async () => {
    const book = anItem('Kindred', { pages: null });
    fakeLibrary(book);
    let posts = 0;
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, async () => {
        posts += 1;
        await delay('infinite');
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    const { user } = renderApp('/library', en);

    await user.dblClick(await screen.findByRole('button', { name: 'Start Kindred' }));

    expect(screen.getByRole('button', { name: 'Start Kindred' })).toBeDisabled();
    await delay(50);
    expect(posts).toBe(1);
  });

  it('refuses a Length that is not a whole number', async () => {
    const book = anItem('Kindred', { pages: null });
    const held = fakeLibrary(book);
    const startUrl = apiUrl(getCreateReadingUrl(book.id));
    server.use(
      http.post(startUrl, () => {
        held.items = [{ ...book, reading_status: 'reading', current_reading: { id: 'r1' } }];
        return HttpResponse.json(aReading(book), { status: 201 });
      }),
    );
    const { user } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'Start Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Add the page count' }));
    await user.type(await screen.findByLabelText('Page count'), '12.5');
    await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('A whole number from 0 to 100000.')).toBeVisible();
  });

  it('shows a book alone at its address', async () => {
    const { edition } = anItem('Kindred');
    fakeLibrary();
    const editionUrl = apiUrl(getGetEditionUrl(edition.id));
    const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
    server.use(
      http.get(editionUrl, () => HttpResponse.json(edition)),
      http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
    );
    renderApp(`/books/${edition.id}`, en);
    expect(await screen.findByRole('heading', { name: 'Kindred' })).toBeVisible();
    expect(screen.queryByRole('navigation', { name: 'Your list' })).not.toBeInTheDocument();
  });
});

describe('Wishlist', () => {
  it('marks a book as yours and keeps it there', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(book);
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      http.patch(itemUrl, () => {
        held.items = [{ ...book, ownership: 'owned' }];
        return HttpResponse.json(held.items[0]);
      }),
    );
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Got it: Kindred' }));

    expect(await screen.findByText('Now in your books')).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Got it: Kindred' })).not.toBeInTheDocument();
  });

  it('counts a book just got among those searched', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(book);
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      http.patch(itemUrl, () => {
        held.items = [{ ...book, ownership: 'owned' }];
        return HttpResponse.json(held.items[0]);
      }),
    );
    const { user } = renderApp('/library/wishlist?q=kin', en);

    await user.click(await screen.findByRole('button', { name: 'Got it: Kindred' }));

    expect(await screen.findByText('Now in your books')).toBeVisible();
    expect(screen.getByText('1 of 1')).toBeVisible();
  });

  it('drops an earlier failure once something else is pressed', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist', rating: 4 });
    fakeLibrary(book);
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      ...quotesAndLoans(book),
      http.patch(itemUrl, () => problemResponse(aProblem(404, 'not_found'))),
    );
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Got it: Kindred' }));
    expect(await screen.findByRole('alert')).toBeVisible();

    await user.click(screen.getByRole('button', { name: 'Remove Kindred' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Cancel' }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('keeps a book just got through a change of sort', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(book, anItem('Atonement', { ownership: 'wishlist' }));
    const itemUrl = apiUrl(getUpdateLibraryItemUrl(book.id));
    server.use(
      http.patch(itemUrl, () => {
        held.items = [{ ...book, ownership: 'owned' }, ...held.items.slice(1)];
        return HttpResponse.json(held.items[0]);
      }),
    );
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Got it: Kindred' }));
    await user.click(screen.getByRole('button', { name: /Recently added/ }));
    await user.click(await screen.findByRole('menuitemradio', { name: 'Title' }));

    await waitFor(() => {
      expect(titles()).toEqual(['Atonement', 'Kindred']);
    });
    expect(screen.getByText('Now in your books')).toBeVisible();
  });

  it('moves focus to the next book after a removal', async () => {
    const next = anItem('Atonement', { ownership: 'wishlist' });
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(next, book);
    const removalUrl = apiUrl(getRemoveLibraryItemUrl(book.id));
    server.use(
      ...quotesAndLoans(book),
      http.delete(removalUrl, () => {
        held.items = [next];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Kindred' }));

    await waitFor(() => {
      expect(screen.getByRole('link', { name: 'Atonement' })).toHaveFocus();
    });
  });

  it('moves focus to the clear button when the only searched book is removed', async () => {
    const other = anItem('Atonement', { ownership: 'wishlist' });
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(other, book);
    const removalUrl = apiUrl(getRemoveLibraryItemUrl(book.id));
    server.use(
      ...quotesAndLoans(book),
      http.delete(removalUrl, () => {
        held.items = [other];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/library/wishlist?q=kindred', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Kindred' }));

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'Clear search' })).toHaveFocus();
    });
  });

  it('removes a book with nothing recorded without asking', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist' });
    const held = fakeLibrary(book);
    const itemUrl = apiUrl(getRemoveLibraryItemUrl(book.id));
    server.use(
      ...quotesAndLoans(book),
      http.delete(itemUrl, () => {
        held.items = [];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Kindred' }));

    expect(await screen.findByText('Keep the books you’d love to have here.')).toBeVisible();
  });

  it('asks first, naming what would be lost', async () => {
    const book = anItem('Kindred', { ownership: 'wishlist', rating: 4 });
    fakeLibrary(book);
    server.use(...quotesAndLoans(book, [aQuote(book)]));
    const { user } = renderApp('/library/wishlist', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Kindred' }));

    expect(await screen.findByRole('alertdialog')).toHaveTextContent('This will be lost for good: your rating and your quotes.');
  });
});

describe('A position typed from the menu of a book in My library', () => {
  it('is not left without a question', async () => {
    fakeLibrary(anItem('Kindred', { reading: true }));
    const { user, router } = renderApp('/library', en);

    await user.click(await screen.findByRole('button', { name: 'More actions: Kindred' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Log where I am' }));
    await user.type(await screen.findByRole('textbox', { name: /page/i }), '12');
    await act(async () => {
      void router.navigate({ to: '/circle' });
      await Promise.resolve();
    });

    expect(await screen.findByRole('alertdialog', { name: 'Leave without saving?' })).toBeVisible();
  });
});

describe('A Finish that was refused', () => {
  it('is said no longer once the book is abandoned instead', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    const readingUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(
      http.patch(readingUrl, async ({ request }) => {
        const sent = (await request.json()) as { outcome?: string };
        if (sent.outcome !== 'abandoned') return problemResponse(aProblem(503, 'unavailable'));
        held.items = [{ ...book, reading_status: 'abandoned', current_reading: { id: `${book.id}-r` } }];
        return HttpResponse.json(aReading(book, { outcome: 'abandoned' }));
      }),
    );
    const { user } = renderApp('/library', en);

    await finish(user);
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'More actions: Kindred' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Abandon reading' }));

    expect(await screen.findByText('Abandoned.')).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

/** The one timer of a shelf's book, and what its stop was sent. */
function shelfTimer(book: ReturnType<typeof anItem>, started_at?: string) {
  const held: { running: unknown; sent: unknown; start: () => void } = { running: null, sent: undefined, start: () => undefined };
  const at = new Date().toISOString();
  const ended = { id: 's', started_at: at, ended_at: at, paused_seconds: 0, read_minutes: 1 };
  const running = {
    id: 's',
    item_id: book.id,
    reading_id: `${book.id}-r`,
    edition_id: book.edition.id,
    title: book.edition.title,
    started_at: started_at ?? at,
    paused_seconds: 0,
    asks: { unit: 'page', current: 40 },
  };
  const stop = async ({ request }: { request: Request }) => {
    held.sent = await request.json();
    held.running = null;
    return HttpResponse.json(ended);
  };
  held.start = () => {
    held.running = running;
  };
  const start = () => {
    held.start();
    return HttpResponse.json({ ...ended, ended_at: null }, { status: 201 });
  };
  const read = () => HttpResponse.json({ sitting: held.running });
  const urls = {
    running: apiUrl(getGetRunningSittingUrl()),
    start: apiUrl(getStartSittingUrl(book.id, `${book.id}-r`)),
    stop: apiUrl(getStopSittingUrl(book.id, `${book.id}-r`, 's')),
  };
  server.use(http.get(urls.running, read), http.post(urls.start, start), http.post(urls.stop, stop));
  return held;
}

describe('The timer of a book on a shelf', () => {
  it('starts and stops under the cover, asking where you are in a dialog', async () => {
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    const asked = shelfTimer(book);
    const { user } = renderApp('/library', en);

    expect(screen.queryByRole('button', { name: 'Finish Kindred' })).not.toBeInTheDocument();
    await user.click(await screen.findByRole('button', { name: 'Start timer: Kindred' }));
    await user.click(await screen.findByRole('button', { name: 'Stop timer: Kindred' }));
    await user.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: 'Stop timer: Kindred' })).toHaveFocus();
    await user.click(screen.getByRole('button', { name: 'Stop timer: Kindred' }));
    const dialog = await screen.findByRole('dialog');
    await user.click(within(dialog).getByRole('button', { name: 'Stop and save' }));

    expect(await screen.findByText(/^Stopped after/)).toBeVisible();
    expect(asked.sent).toMatchObject({ position: 40 });
  });
});

describe('The pause in the menu of a book on a shelf', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('goes once the timer is over a day old', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.setSystemTime('2026-03-10T12:00:00Z');
    const book = anItem('Kindred', { reading: true });
    fakeLibrary(book);
    // A minute short of a day.
    shelfTimer(book, '2026-03-09T12:01:00Z').start();
    const { user } = renderApp('/library', en);
    await screen.findByRole('button', { name: 'Stop timer: Kindred' });
    await user.click(screen.getByRole('button', { name: 'More actions: Kindred' }));
    expect(await screen.findByRole('menuitem', { name: /^Pause/ })).toBeVisible();
    await user.keyboard('{Escape}');

    await act(() => vi.advanceTimersByTimeAsync(120_000));
    await user.click(screen.getByRole('button', { name: 'More actions: Kindred' }));

    expect(await screen.findByRole('menuitem', { name: 'Finish' })).toBeVisible();
    expect(screen.queryByRole('menuitem', { name: /^Pause/ })).not.toBeInTheDocument();
  });
});

describe('The timer in the header', () => {
  it('leads to the book while its timer runs, and goes once the book is finished', async () => {
    const book = anItem('Kindred', { reading: true });
    const held = fakeLibrary(book);
    const timed = shelfTimer(book);
    timed.start();
    const finished = () => {
      held.items = [{ ...book, reading_status: 'finished' }];
      timed.running = null;
      return HttpResponse.json(aReading(book, { outcome: 'finished' }));
    };
    const readingUrl = apiUrl(getUpdateReadingUrl(book.id, `${book.id}-r`));
    server.use(http.patch(readingUrl, finished));
    const { user } = renderApp('/library', en);

    expect(await screen.findByRole('link', { name: 'Timer running: Kindred' })).toHaveAttribute('href', `/books/${book.edition.id}`);
    await finish(user);

    expect(await screen.findByText('Finished. Rate it? The timer stopped, your time is kept.')).toBeVisible();
    expect(screen.queryByRole('link', { name: 'Timer running: Kindred' })).not.toBeInTheDocument();
  });
});

const inTides = (position: number) => ({ series: [{ series_id: 'tides', name: 'Tides', position }] });

describe('a Library of audio and print', () => {
  it('sorts by Series, in order, those outside any last', async () => {
    fakeLibrary(anItem('Alone'), anItem('Second', inTides(2)), anItem('First', inTides(1)));
    renderApp('/library?sort=series', en);

    await screen.findByText('3 books');
    expect(titles()).toEqual(['First', 'Second', 'Alone']);
  });

  it('says on a print book that you listened to it', async () => {
    const heard = anItem('Kindred (Full-Cast Edition)', { format: 'audio', author: 'O. E. Butler', finished: '2026-01-02' });
    fakeLibrary(heard, anItem('Kindred', { author: 'O.E. Butler' }), anItem('Kindred', { author: 'Someone Else' }));
    renderApp('/library', en);

    await screen.findByText('3 books');
    expect(screen.getAllByText('Listened to in audio')).toHaveLength(1);
  });
});
