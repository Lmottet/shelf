import { screen, act as settle, waitFor, within } from '@testing-library/react';
import { http, HttpResponse, type HttpHandler, type HttpResponseResolver } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddBorrowedItemUrl,
  getAddLibraryItemUrl,
  getAddQuoteUrl,
  getApplyTagUrl,
  getCreateReadingUrl,
  getCreateSeriesUrl,
  getDetachTagUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getGetRunningSittingUrl,
  getListBorrowedLoansUrl,
  getListItemQuotesUrl,
  getListLibraryItemLoansUrl,
  getListLibraryItemQuotesUrl,
  getListOwnSuggestionsUrl,
  getListProgressEntriesUrl,
  getListReadingsUrl,
  getListTagsUrl,
  getListUserNamesUrl,
  getRemoveEditionSeriesUrl,
  getRemoveLibraryItemUrl,
  getSetEditionSeriesUrl,
  getStartLoanUrl,
  getUpdateLibraryItemUrl,
  getUpdateReadingUrl,
  getViewLibraryUrl,
  type EditionHolders,
  type Loan,
  type NewQuote,
  type NewReading,
  type OwnLibraryItem,
  type Quote,
  type UpdateItem,
  type UpdateReading,
} from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, aQuote, aReading, fakeLibrary } from '@/test/library';
import { itemLoansUrl } from '@/test/member-library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const [get, post, put, patch, del] = (['get', 'post', 'put', 'patch', 'delete'] as const).map(
  (method) => (path: string, resolver: HttpResponseResolver) => http[method](apiUrl(path), resolver),
) as [Handle, Handle, Handle, Handle, Handle];
type Handle = (path: string, resolver: HttpResponseResolver) => HttpHandler;
const nobody: EditionHolders = { owners: [], others: [], same_tome: [] };

/** What the page reads of one book of yours, or of one you do not hold. */
function reads(item: OwnLibraryItem, { quotes = [], holders = nobody }: { quotes?: Quote[]; holders?: EditionHolders } = {}) {
  server.use(
    get(getGetEditionUrl(item.edition.id), () => HttpResponse.json(item.edition)),
    get(getGetEditionHoldersUrl(item.edition.id), () => HttpResponse.json(holders)),
    get(getListItemQuotesUrl(item.id), () => HttpResponse.json(quotes)),
    get(itemLoansUrl(item.id), () => HttpResponse.json([])),
    get(getListBorrowedLoansUrl(), () => HttpResponse.json([])),
    get(getListReadingsUrl(item.id), () => HttpResponse.json(item.current_reading ? [aReading(item)] : [])),
  );
}

/** A Loan a member recorded having lent you, as the read of your item shows it. */
const fromMember = (item: OwnLibraryItem, changes: Partial<Loan> = {}) =>
  get(itemLoansUrl(item.id), () =>
    HttpResponse.json([
      {
        id: 'loan-1',
        way: 'borrowed',
        is_own: false,
        other: { kind: 'user', id: 'u2', display_name: 'Lou' },
        edition: item.edition,
        library_item_id: item.id,
        ...changes,
      },
    ]),
  );

const open = (item: OwnLibraryItem, search = '') => renderApp(`/books/${item.edition.id}${search}`, en);

/** Chooses an entry of the "Actions" menu. */
async function act(user: ReturnType<typeof renderApp>['user'], name: string) {
  await user.click(await screen.findByRole('button', { name: 'Actions' }));
  await user.click(await screen.findByRole('menuitem', { name }));
}

/** Grace holds the book too, with a spoiler written about it. */
function graceHas(item: OwnLibraryItem) {
  reads(item, {
    holders: {
      owners: [{ library_id: 'lib-2', item_id: item.id, lent: true, user: { id: 'u-2', display_name: 'Grace' } }],
      others: [],
      same_tome: [],
    },
  });
  server.use(
    get(getViewLibraryUrl('lib-2'), () =>
      HttpResponse.json({
        library: { id: 'lib-2', is_own: false, owner: { id: 'u-2', display_name: 'Grace' } },
        items: [{ ...item, lent: true, notes: null }],
      }),
    ),
    get(getListLibraryItemQuotesUrl('lib-2', item.id), () => HttpResponse.json([{ ...aQuote(item), text: 'The ending.', spoiler: true }])),
    get(getListLibraryItemLoansUrl('lib-2', item.id), () => HttpResponse.json([])),
  );
}

/** Answers "Who from?" with someone outside the group. */
async function answerLender(user: ReturnType<typeof open>['user'], form: HTMLElement) {
  await user.selectOptions(within(form).getByLabelText('Lent by'), 'Someone else');
  await user.type(within(form).getByRole('textbox', { name: 'Their name' }), 'Lou');
  await user.click(within(form).getByRole('button', { name: 'Save' }));
}

describe('A book', () => {
  it('shows the book, your copy and what can be added to it', async () => {
    const item = anItem('Piranesi', { author: 'Susanna Clarke' });
    fakeLibrary(item);
    reads(item);
    open(item);

    expect(await screen.findByRole('heading', { level: 1, name: 'Piranesi' })).toBeVisible();
    expect(screen.getByRole('link', { name: 'Susanna Clarke' })).toBeVisible();
    const copy = screen.getByRole('region', { name: 'Your copy' });
    expect(await within(copy).findByRole('button', { name: 'Start Piranesi' })).toBeVisible();
    expect(await within(copy).findByRole('button', { name: 'Add a quote' })).toBeVisible();
    expect(screen.queryByRole('region', { name: 'Who has it' })).not.toBeInTheDocument();
  });

  it('offers the three ways to have a book you do not hold, and adds it', async () => {
    const item = anItem('Kindred');
    const library = fakeLibrary();
    reads(item);
    server.use(
      post(getAddLibraryItemUrl(), () => {
        library.items = [item];
        return HttpResponse.json(item, { status: 201 });
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /Owned/i }));
    await screen.findByRole('button', { name: 'Start Kindred' });
    await user.click(screen.getByRole('button', { name: 'Actions' }));
    expect(await screen.findByRole('menuitem', { name: 'Lend' })).toBeVisible();
  });

  it('asks nothing when a member with no name recorded lending it', async () => {
    const item = { ...anItem('Kindred'), ownership: 'borrowed' as const };
    const library = fakeLibrary();
    reads(item);
    const loan = { id: 'loan-1', edition: item.edition, way: 'borrowed', is_own: false, other: { kind: 'user', id: 'u2', display_name: null } };
    server.use(
      get(getListBorrowedLoansUrl(), () => HttpResponse.json([loan])),
      post(getAddBorrowedItemUrl(loan.id), () => {
        library.items = [item];
        return HttpResponse.json(item, { status: 201 });
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /borrowed/i }));

    await waitFor(() => {
      expect(screen.queryByRole('button', { name: /borrowed: kindred/i })).not.toBeInTheDocument();
    });
    // The form would come a moment after the book.
    await expect(screen.findByRole('combobox', { name: 'Lent by' }, { timeout: 500 })).rejects.toThrow();
  });

  it('abandons a Reading today, and offers to resume or start over', async () => {
    const item = anItem('Kindred', { reading: true });
    const library = fakeLibrary(item);
    reads(item);
    const sent: UpdateReading[] = [];
    server.use(
      patch(getUpdateReadingUrl(item.id, `${item.id}-r`), async ({ request }) => {
        sent.push((await request.json()) as UpdateReading);
        library.items = [{ ...item, reading_status: 'abandoned' }];
        return HttpResponse.json(aReading(item, { outcome: 'abandoned' }));
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /^Actions: / }));
    await user.click(await screen.findByRole('menuitem', { name: 'Abandon reading' }));
    expect(await screen.findByRole('button', { name: 'Resume' })).toBeVisible();
    expect(screen.getByRole('button', { name: 'Start Kindred over' })).toBeVisible();
    expect(sent).toEqual([{ outcome: 'abandoned', finished_on: expect.stringMatching(/^\d{4}-\d\d-\d\d$/) as string }]);

    await user.click(screen.getByRole('button', { name: 'Resume' }));
    await waitFor(() => {
      expect(sent.at(-1)).toEqual({ finished_on: null });
    });
  });

  it('writes a Quote in place, and says what keeps it from being saved', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    const quotes: Quote[] = [];
    reads(item, { quotes });
    const sent: NewQuote[] = [];
    server.use(
      post(getAddQuoteUrl(item.id), async ({ request }) => {
        const quote = (await request.json()) as NewQuote;
        sent.push(quote);
        quotes.push({ ...aQuote(item), text: quote.text });
        return HttpResponse.json(quotes[0], { status: 201 });
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Add a quote' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expectRefused('Passage', 'Type the passage.');
    await user.type(screen.getByRole('textbox', { name: 'Passage' }), 'I lost an arm.');
    await user.type(screen.getByRole('textbox', { name: 'Number' }), '9');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('I lost an arm.', { selector: 'blockquote' })).toBeVisible();
    // The button that opened the form is there again, and has focus back.
    expect(screen.getByRole('button', { name: 'Add a quote' })).toHaveFocus();
    expect(sent).toEqual([{ text: 'I lost an arm.', location: { kind: 'page', number: 9 }, comment: null, spoiler: false }]);
  });

  it('says why a save was refused, where the action was', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    server.use(patch(getUpdateLibraryItemUrl(item.id), () => problemResponse(aProblem(409, 'loan_open'))));
    const { user } = open(item);

    await screen.findByRole('button', { name: 'Start Kindred' });
    await act(user, 'Move to wishlist');
    expect(await screen.findByRole('alert')).toBeVisible();
  });

  it('takes a book out of a Series only once confirmed', async () => {
    const item = anItem('Kindred');
    item.edition.series = [{ series_id: 's-1', name: 'Patternist', position: 1 }];
    fakeLibrary(item);
    reads(item);
    let removed = 0;
    server.use(
      del(getRemoveEditionSeriesUrl(item.edition.id, 's-1'), () => {
        removed += 1;
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = open(item);

    await act(user, 'Edit the position in Patternist');
    await user.click(await screen.findByRole('button', { name: 'Remove from Patternist' }));
    const dialog = await screen.findByRole('alertdialog');
    expect(removed).toBe(0);
    await user.click(within(dialog).getByRole('button', { name: 'Remove' }));

    await waitFor(() => {
      expect(removed).toBe(1);
    });
  });

  it('asks before removing a book with something recorded, and names it', async () => {
    const item = anItem('Kindred', { rating: 4 });
    const library = fakeLibrary(item);
    reads(item, { quotes: [aQuote(item)] });
    server.use(
      del(getRemoveLibraryItemUrl(item.id), () => {
        library.items = [];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = open(item);

    await screen.findByRole('button', { name: 'Start Kindred' });
    await act(user, 'Remove from my books');
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent(/rating/i);
    await user.click(within(dialog).getByRole('button', { name: 'Remove' }));
    // The page stays, and offers the book again.
    expect(await screen.findByRole('button', { name: /Owned/i })).toBeVisible();
  });

  it('says a Loan is still open before removing a book a member recorded lending you', async () => {
    const item = { ...anItem('Kindred'), ownership: 'borrowed' as const };
    fakeLibrary(item);
    reads(item);
    const loan = {
      id: 'loan-1',
      edition: item.edition,
      way: 'borrowed',
      is_own: false,
      other: { kind: 'user', id: 'u2', display_name: 'Lou' },
      library_item_id: item.id,
    };
    server.use(
      get(getListBorrowedLoansUrl(), () => HttpResponse.json([loan])),
      fromMember(item),
    );
    const { user } = open(item);

    await screen.findByRole('button', { name: 'Start Kindred' });
    await act(user, 'Remove from my books');

    expect(await screen.findByRole('alertdialog')).toHaveTextContent('You still have it on loan.');
  });

  it('shows someone’s copy in the place of yours, their spoilers hidden until pressed', async () => {
    const item = anItem('Kindred');
    fakeLibrary();
    graceHas(item);
    const { user, router } = open(item);

    await user.click(await screen.findByRole('link', { name: 'Grace' }));
    expect(await screen.findByRole('heading', { name: 'Grace’s copy' })).toBeVisible();
    await user.click(await screen.findByRole('button', { name: 'Show spoiler' }));
    expect(screen.getByText('The ending.')).toBeVisible();
    expect(screen.queryByRole('heading', { name: 'Readings' })).not.toBeInTheDocument();

    expect(screen.getByRole('heading', { name: 'You don’t have it' })).toBeVisible();
    expect(screen.getByRole('button', { name: /Add as owned/ })).toBeVisible();
    expect(screen.queryByRole('link', { name: 'See your copy' })).not.toBeInTheDocument();
    expect(router.state.location.search).not.toEqual({});
  });

  it.each([
    [12, '12%'],
    [null, 'p. 42'],
  ])('shows where they are in their copy, with a percentage of %s', async (percent, shown) => {
    const item = anItem('Kindred', { reading: true });
    fakeLibrary();
    graceHas({ ...item, progress: { unit: 'page', position: 42, on: '2026-01-02', percent } });
    open(item, '?with=lib-2');

    const copy = await screen.findByRole('region', { name: 'Grace’s copy' });
    expect(await within(copy).findByText(shown, { exact: false })).toBeVisible();
  });

  it('adds a book you do not have from someone’s copy, and stays on it', async () => {
    const item = anItem('Kindred');
    const library = fakeLibrary();
    graceHas(item);
    server.use(
      post(getAddLibraryItemUrl(), () => {
        library.items = [item];
        return HttpResponse.json(item, { status: 201 });
      }),
    );
    const { user, router } = open(item, '?with=lib-2');

    await user.click(await screen.findByRole('button', { name: 'Add as owned: Kindred' }));

    expect(await screen.findByRole('link', { name: 'See your copy' })).toBeVisible();
    expect(screen.getByRole('heading', { name: 'Grace’s copy' })).toBeVisible();
    expect(router.state.location.search).toEqual({ with: 'lib-2' });
  });

  it('asks who lent a book borrowed from someone’s copy before taking it', async () => {
    const item = { ...anItem('Kindred'), ownership: 'borrowed' as const };
    const library = fakeLibrary();
    graceHas(item);
    const sent: string[] = [];
    server.use(
      get(getListBorrowedLoansUrl(), () => HttpResponse.json([])),
      post(getAddLibraryItemUrl(), () => {
        sent.push('add');
        library.items = [item];
        return HttpResponse.json(item, { status: 201 });
      }),
      post(getStartLoanUrl(item.id), () => {
        sent.push('loan');
        return HttpResponse.json({}, { status: 201 });
      }),
    );
    const { user, router } = open(item, '?with=lib-2');

    await user.click(await screen.findByRole('button', { name: 'Borrowed: Kindred' }));
    const form = await screen.findByRole('form', { name: 'Who from?' });
    expect(sent).toEqual([]);
    await answerLender(user, form);

    await waitFor(() => {
      expect(sent).toEqual(['add', 'loan']);
    });
    expect(router.state.location.search).toEqual({ with: 'lib-2' });
  });

  it('borrows nothing when the question of who lent it is closed', async () => {
    const item = anItem('Kindred');
    fakeLibrary();
    graceHas(item);
    server.use(get(getListBorrowedLoansUrl(), () => HttpResponse.json([])));
    const { user } = open(item, '?with=lib-2');

    await user.click(await screen.findByRole('button', { name: 'Borrowed: Kindred' }));
    // An add here would have no handler and fail the test.
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Cancel' }));

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Borrowed: Kindred' })).toBeEnabled();
  });

  it('keeps what you were typing while you look at someone else’s copy', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    graceHas(item);
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Add notes' }));
    await user.type(screen.getByRole('textbox', { name: /notes/i }), 'Half a thought');
    await user.click(screen.getByRole('link', { name: 'Grace' }));
    expect(await screen.findByRole('heading', { name: 'Grace’s copy' })).toBeVisible();
    await user.click(screen.getByRole('link', { name: 'See your copy' }));

    expect(await screen.findByRole('textbox', { name: /notes/i })).toHaveValue('Half a thought');
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it('ignores a person who does not have the book, and says so of a book that does not exist', async () => {
    const item = anItem('Kindred');
    fakeLibrary();
    reads(item);
    server.use(
      get(getViewLibraryUrl('lib-9'), () => problemResponse(aProblem(404, 'not_found'))),
      get(getGetEditionUrl('nothing'), () => problemResponse(aProblem(404, 'not_found'))),
    );
    const first = open(item, '?with=lib-9');
    expect(await screen.findByRole('heading', { name: 'Your copy' })).toBeVisible();
    first.unmount();

    renderApp('/books/nothing', en);
    expect(await screen.findByRole('heading', { name: /not found|no such|nothing/i })).toBeVisible();
  });

  it('keeps the Reading being read in its card, out of the list of past ones', async () => {
    const item = anItem('Kindred', { reading: true });
    fakeLibrary(item);
    reads(item);
    open(item);

    expect(await screen.findByRole('button', { name: /^Actions: Reading/ })).toBeVisible();
    expect(await screen.findByRole('button', { name: 'Add a past reading' })).toBeVisible();
    expect(screen.queryByRole('region', { name: 'Readings' })).not.toBeInTheDocument();
  });

  it('does not ask from whom once a Loan is recorded, even returned', async () => {
    const item = { ...anItem('Kindred'), ownership: 'borrowed' as const };
    fakeLibrary(item);
    reads(item);
    const loan = {
      id: 'loan-1',
      edition: item.edition,
      way: 'borrowed',
      is_own: false,
      other: { kind: 'user', id: 'u2', display_name: 'Lou' },
      library_item_id: item.id,
      returned_on: '2026-01-20',
    };
    server.use(
      get(getListBorrowedLoansUrl(), () => HttpResponse.json([loan])),
      fromMember(item, { returned_on: '2026-01-20' }),
    );
    open(item);

    expect(await screen.findByText(/Lou/)).toBeVisible();
    expect(screen.queryByRole('button', { name: /who from/i })).not.toBeInTheDocument();
  });

  it('says not found for an address that is not one', async () => {
    fakeLibrary();
    server.use(
      get(getGetEditionUrl('abc'), () => problemResponse(aProblem(400, 'bad_request'))),
      get(getGetEditionHoldersUrl('abc'), () => problemResponse(aProblem(400, 'bad_request'))),
    );
    renderApp('/books/abc', en);

    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeVisible();
  });

  it('asks from whom once you say a book is borrowed', async () => {
    const item = anItem('Kindred');
    const library = fakeLibrary(item);
    reads(item);
    const sent: string[] = [];
    server.use(
      patch(getUpdateLibraryItemUrl(item.id), () => {
        sent.push('change');
        library.items = [{ ...item, ownership: 'borrowed' }];
        return HttpResponse.json(library.items[0]);
      }),
      post(getStartLoanUrl(item.id), () => {
        sent.push('loan');
        return HttpResponse.json({}, { status: 201 });
      }),
    );
    const { user } = open(item);

    await screen.findByRole('button', { name: 'Start Kindred' });
    await act(user, 'It’s borrowed');
    const form = await screen.findByRole('form', { name: 'Who from?' });
    expect(sent).toEqual([]);
    await answerLender(user, form);
    await waitFor(() => {
      expect(sent).toEqual(['change', 'loan']);
    });
  });

  it('offers neither to lend nor to borrow an audiobook', async () => {
    const book = anItem('Piranesi', { format: 'audio' });
    fakeLibrary(book);
    reads(book);
    const { user } = open(book);

    await user.click(await screen.findByRole('button', { name: 'Actions' }));

    expect(await screen.findByRole('menuitem', { name: /wishlist/i })).toBeVisible();
    expect(screen.queryByRole('menuitem', { name: 'Lend' })).not.toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: /borrowed/i })).not.toBeInTheDocument();
  });

  it('does not offer as borrowed an audiobook seen on someone’s copy', async () => {
    const item = anItem('Piranesi', { format: 'audio' });
    fakeLibrary();
    graceHas(item);
    open(item, '?with=lib-2');

    expect(await screen.findByRole('button', { name: 'Add as owned: Piranesi' })).toBeVisible();
    expect(screen.queryByRole('button', { name: /borrowed/i })).not.toBeInTheDocument();
  });

  it('offers only what concerns the book itself when you do not hold it', async () => {
    const item = anItem('Kindred');
    fakeLibrary();
    reads(item);
    const { user } = open(item);

    await screen.findByRole('button', { name: /Owned/i });
    await user.click(screen.getByRole('button', { name: 'Actions' }));
    expect(await screen.findByRole('menuitem', { name: 'Add to a series' })).toBeVisible();
    expect(screen.queryByRole('menuitem', { name: 'Lend' })).not.toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: 'Remove from my books' })).not.toBeInTheDocument();
  });

  it('adds a past Reading with its end left unknown, not today', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const sent: NewReading[] = [];
    server.use(
      post(getCreateReadingUrl(item.id), async ({ request }) => {
        sent.push((await request.json()) as NewReading);
        return HttpResponse.json(aReading(item, { outcome: 'finished' }), { status: 201 });
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Add a past reading' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent).toEqual([{ outcome: 'finished' }]);
    });
  });

  it('creates a Series on the way to putting the book in it', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const sent: unknown[] = [];
    server.use(
      http.get(apiUrl('/series'), () => HttpResponse.json([])),
      post(getCreateSeriesUrl(), async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json({ id: 's-1', name: 'Patternist' }, { status: 201 });
      }),
      put(getSetEditionSeriesUrl(item.edition.id, 's-1'), async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json(item.edition);
      }),
    );
    const { user } = open(item);

    await act(user, 'Add to a series');
    await user.type(await screen.findByRole('textbox', { name: 'Series' }), 'Patternist');
    await user.type(screen.getByRole('textbox', { name: 'Position' }), '2,5');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent).toEqual([{ name: 'Patternist' }, { position: 2.5 }]);
    });
  });

  it('offers the Series already there as its name is typed, and takes the one pressed', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const sent: unknown[] = [];
    server.use(
      http.get(apiUrl('/series'), () => HttpResponse.json([{ id: 's-1', name: 'Patternist' }])),
      // The API answers the Series that has the name.
      post(getCreateSeriesUrl(), () => HttpResponse.json({ id: 's-1', name: 'Patternist' })),
      put(getSetEditionSeriesUrl(item.edition.id, 's-1'), async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json(item.edition);
      }),
    );
    const { user } = open(item);

    await act(user, 'Add to a series');
    await user.type(await screen.findByRole('textbox', { name: 'Series' }), 'patt');
    await user.click(await screen.findByRole('button', { name: 'Patternist' }));

    expect(screen.getByRole('textbox', { name: 'Series' })).toHaveValue('Patternist');
    expect(screen.getByRole('textbox', { name: 'Position' })).toHaveFocus();
    expect(screen.queryByRole('button', { name: 'Patternist' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(sent).toEqual([{}]);
    });
  });

  it('says when saving would make a new Series, and Enter saves nothing while others match', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const sent: unknown[] = [];
    server.use(
      http.get(apiUrl('/series'), () => HttpResponse.json([{ id: 's-1', name: 'Patternist' }])),
      // The API answers the Series that has the name.
      post(getCreateSeriesUrl(), () => HttpResponse.json({ id: 's-1', name: 'Patternist' })),
      put(getSetEditionSeriesUrl(item.edition.id, 's-1'), async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json(item.edition);
      }),
    );
    const { user } = open(item);

    await act(user, 'Add to a series');
    await user.type(await screen.findByRole('textbox', { name: 'Series' }), 'Patt');
    expect(await screen.findByText('New series: saving will create it.')).toBeVisible();
    await user.keyboard('{Enter}');
    await user.click(screen.getByRole('button', { name: 'Patternist' }));
    await waitFor(() => {
      expect(screen.queryByText('New series: saving will create it.')).not.toBeInTheDocument();
    });
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(sent).toEqual([{}]);
    });
  });

  it('goes straight back to the list from a copy opened beside it', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item, {
      holders: {
        owners: [{ library_id: 'lib-2', item_id: item.id, lent: false, user: { id: 'u-2', display_name: 'Grace' } }],
        others: [],
        same_tome: [],
      },
    });
    server.use(get(getViewLibraryUrl('lib-2'), () => problemResponse(aProblem(404, 'not_found'))));
    const { user, router } = renderApp('/library?q=Kin', en);

    await user.click(await screen.findByRole('link', { name: 'Kindred' }));
    await user.click(await screen.findByRole('link', { name: 'Grace' }));
    await waitFor(() => {
      expect(router.state.location.search).toEqual({ with: 'lib-2' });
    });
    await user.click(screen.getByRole('button', { name: /Back to the list/ }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/library');
    });
    expect(router.state.location.search).toEqual({ q: 'Kin' });
  });
});

/** Refuses one ownership with 409 and takes any other. */
function refusingOwnership(item: OwnLibraryItem, library: ReturnType<typeof fakeLibrary>, refused: 'owned' | 'wishlist') {
  server.use(
    patch(getUpdateLibraryItemUrl(item.id), async ({ request }) => {
      const { ownership } = (await request.json()) as UpdateItem;
      if (!ownership || ownership === refused) return problemResponse(aProblem(409, 'loan_open'));
      library.items = [{ ...item, ownership }];
      return HttpResponse.json(library.items[0]);
    }),
  );
}

/** Leaving the page asks first. */
async function expectAsked(router: ReturnType<typeof renderApp>['router']) {
  await settle(async () => {
    void router.navigate({ to: '/circle' });
    await Promise.resolve();
  });
  expect(await screen.findByRole('alertdialog', { name: 'Leave without saving?' })).toBeVisible();
}

describe('What a book page does with what was typed', () => {
  it('asks before leaving when only the kind of a Quote’s location changed', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item, { quotes: [{ ...aQuote(item), location: { kind: 'page', number: 3 } }] });
    const { user, router } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Actions: quote 1' }));
    await user.click(screen.getByRole('menuitem', { name: 'Edit' }));
    await user.selectOptions(screen.getByRole('combobox', { name: 'Where' }), 'chapter');

    await expectAsked(router);
  });

  it('asks before leaving when only the date of a Loan changed', async () => {
    const item = anItem('Kindred', { ownership: 'borrowed' });
    fakeLibrary(item);
    reads(item);
    const { user, router } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Who from?' }));
    const since = await screen.findByLabelText('Since');
    await user.clear(since);
    await user.type(since, '2026-01-05');

    await expectAsked(router);
  });

  it('keeps a typed name as typed, even when a member has the same one', async () => {
    const item = anItem('Kindred');
    const loan: Loan = { id: 'loan-1', is_own: true, way: 'lent', edition: item.edition, other: { kind: 'name', name: 'Grace' } };
    fakeLibrary(item);
    reads(item);
    server.use(
      get(itemLoansUrl(item.id), () => HttpResponse.json([loan])),
      get(getListUserNamesUrl(), () => HttpResponse.json([{ id: 'u-2', display_name: 'Grace' }])),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /^Actions: .*Grace/ }));
    await user.click(screen.getByRole('menuitem', { name: 'Edit' }));
    await screen.findByRole('option', { name: 'Grace' });

    expect(screen.getByRole('textbox', { name: 'Their name' })).toHaveValue('Grace');
  });

  it('refuses a return after today', async () => {
    const item = anItem('Kindred');
    const loan: Loan = { id: 'loan-1', is_own: true, way: 'lent', edition: item.edition, other: { kind: 'name', name: 'Lou' } };
    fakeLibrary(item);
    reads(item);
    server.use(
      get(itemLoansUrl(item.id), () => HttpResponse.json([loan])),
      get(getListUserNamesUrl(), () => HttpResponse.json([])),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /^Actions: .*Lou/ }));
    await user.click(screen.getByRole('menuitem', { name: 'Edit' }));
    await user.type(screen.getByLabelText('Returned on'), '2999-01-01');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expectRefused('Returned on', 'Not after today.');
    });
  });

  it('refuses 90 minutes in an entry of the progress history', async () => {
    const item = anItem('Kindred', { finished: '2026-01-20', format: 'audio' });
    fakeLibrary(item);
    reads(item);
    server.use(
      get(getListReadingsUrl(item.id), () => HttpResponse.json([aReading(item, item.current_reading ?? {})])),
      get(getListProgressEntriesUrl(item.id, `${item.id}-r`), () =>
        HttpResponse.json([{ id: 'p1', created_at: item.created_at, on: '2026-01-15', position: 30, unit: 'remaining_minutes', percent: null }]),
      ),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /^Actions: / }));
    await user.click(await screen.findByRole('menuitem', { name: 'Progress' }));
    await user.click(await screen.findByRole('button', { name: /^Actions: .*·/ }));
    await user.click(screen.getByRole('menuitem', { name: 'Edit' }));
    await user.clear(screen.getByRole('textbox', { name: 'Minutes' }));
    await user.type(screen.getByRole('textbox', { name: 'Minutes' }), '90');
    await user.click(screen.getByRole('button', { name: 'Save' }));

    // Nothing is sent: a request here would have no handler and fail the test.
    expectRefused('Minutes', 'Enter hours and minutes, with minutes under 60.');
  });
});

describe('A refusal on a book page', () => {
  it('goes away once another press on whose the book is succeeds', async () => {
    const item = anItem('Kindred', { ownership: 'wishlist' });
    const library = fakeLibrary(item);
    reads(item);
    refusingOwnership(item, library, 'owned');
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Got it' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'I borrowed it' }));

    expect(await screen.findByRole('form', { name: 'Who from?' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('goes away once another entry of the Actions menu succeeds', async () => {
    const item = anItem('Kindred');
    const library = fakeLibrary(item);
    reads(item);
    refusingOwnership(item, library, 'wishlist');
    const { user } = open(item);

    await screen.findByRole('button', { name: 'Start Kindred' });
    await act(user, 'Move to wishlist');
    expect(await screen.findByRole('alert')).toBeVisible();
    await act(user, 'It’s borrowed');

    expect(await screen.findByRole('form', { name: 'Who from?' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('An abandon that was refused', () => {
  it('is no longer said once the book is finished', async () => {
    const item = anItem('Kindred', { reading: true });
    const library = fakeLibrary(item);
    reads(item);
    server.use(
      patch(getUpdateReadingUrl(item.id, `${item.id}-r`), async ({ request }) => {
        const { outcome } = (await request.json()) as UpdateReading;
        if (outcome === 'abandoned') return problemResponse(aProblem(503, 'unavailable'));
        library.items = [{ ...item, reading_status: 'finished' }];
        return HttpResponse.json(aReading(item, { outcome: 'finished' }));
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: /^Actions: / }));
    await user.click(await screen.findByRole('menuitem', { name: 'Abandon reading' }));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Finish Kindred' }));

    expect(await screen.findByRole('button', { name: 'Read Kindred again' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('While the timer runs on the book', () => {
  it('keeps Finish in the Reading’s menu', async () => {
    const item = anItem('Kindred', { reading: true });
    const library = fakeLibrary(item);
    reads(item);
    const sitting = {
      id: 's-1',
      item_id: item.id,
      reading_id: `${item.id}-r`,
      edition_id: item.edition.id,
      title: 'Kindred',
      started_at: new Date().toISOString(),
      paused_seconds: 0,
      asks: null,
    };
    server.use(
      get(getGetRunningSittingUrl(), () => HttpResponse.json({ sitting })),
      patch(getUpdateReadingUrl(item.id, `${item.id}-r`), () => {
        library.items = [{ ...item, reading_status: 'finished' }];
        return HttpResponse.json(aReading(item, { outcome: 'finished' }));
      }),
    );
    const { user } = open(item);

    expect(await screen.findByRole('button', { name: 'Stop timer: Kindred' })).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Finish Kindred' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /^Actions: / }));
    await user.click(await screen.findByRole('menuitem', { name: 'Finish' }));

    expect(await screen.findByRole('button', { name: 'Read Kindred again' })).toBeVisible();
  });
});

describe('A Series that could not be saved', () => {
  it('says why the removal that followed was refused instead', async () => {
    const item = anItem('Kindred');
    item.edition.series = [{ series_id: 's-1', name: 'Patternist', position: 1 }];
    fakeLibrary(item);
    reads(item);
    server.use(
      put(getSetEditionSeriesUrl(item.edition.id, 's-1'), () => problemResponse(aProblem(503, 'unavailable'))),
      del(getRemoveEditionSeriesUrl(item.edition.id, 's-1'), () => problemResponse(aProblem(409, 'conflict'))),
    );
    const { user } = open(item);

    await act(user, 'Edit the position in Patternist');
    await user.click(await screen.findByRole('button', { name: 'Save' }));
    const alert = await screen.findByRole('alert');
    const first = alert.textContent;
    await user.click(screen.getByRole('button', { name: 'Remove from Patternist' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Remove' }));

    await waitFor(() => {
      expect(screen.getByRole('alert').textContent).not.toBe(first);
    });
  });
});

/** The field is marked, and what is wrong with it is said under it. */
function expectRefused(label: string, message: string) {
  const field = screen.getByLabelText(label);
  expect(field).toBeInvalid();
  expect(field).toHaveAccessibleDescription(message);
}

describe('A field of a book page that cannot be saved', () => {
  it('says that a Reading ends before it starts, until the start is corrected', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Add a past reading' }));
    await user.type(screen.getByLabelText('Started on'), '2026-01-10');
    await user.type(screen.getByLabelText('Ended on'), '2026-01-09');
    await user.click(screen.getByRole('button', { name: 'Save' }));
    expectRefused('Ended on', 'It can’t end before it started.');
    await user.clear(screen.getByLabelText('Started on'));

    await waitFor(() => {
      expect(screen.getByLabelText('Ended on')).toBeValid();
    });
  });

  it('asks who lent the book', async () => {
    const item = anItem('Kindred', { ownership: 'borrowed' });
    fakeLibrary(item);
    reads(item);
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Who from?' }));
    const form = await screen.findByRole('form', { name: 'Who from?' });
    await user.click(within(form).getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expectRefused('Lent by', 'Choose who lent it.');
    });
  });

  it('asks for the name of a Series', async () => {
    const item = anItem('Kindred');
    fakeLibrary(item);
    reads(item);
    const { user } = open(item);

    await act(user, 'Add to a series');
    await user.click(await screen.findByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expectRefused('Series', 'Type the series’ name.');
    });
  });

  it('ticks and unticks Tags in place, each shown once', async () => {
    const item = anItem('Kindred', { tags: ['Dragons'] });
    const library = fakeLibrary(item);
    reads(item);
    const tags = [...item.tags, { id: 'Classic', name: 'Classic', color: '#000000', is_mood: false, is_spoiler: false }];
    server.use(
      get(getListTagsUrl(), () => HttpResponse.json(tags)),
      get(getListOwnSuggestionsUrl(), () => HttpResponse.json([])),
      put(getApplyTagUrl(item.id, 'Classic'), () => {
        library.items = [{ ...item, tags }];
        return new HttpResponse(null, { status: 204 });
      }),
      del(getDetachTagUrl(item.id, 'Classic'), () => {
        library.items = [item];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = open(item);

    await user.click(await screen.findByRole('button', { name: 'Add a tag' }));
    const classic = await screen.findByRole('button', { name: 'Classic' });
    expect(screen.getByRole('button', { name: 'Dragons' })).toHaveAttribute('aria-pressed', 'true');
    expect(classic).toHaveAttribute('aria-pressed', 'false');
    // The removable pill would say the same a second time.
    expect(screen.queryByRole('button', { name: 'Remove the tag Dragons' })).not.toBeInTheDocument();

    await user.click(classic);
    expect(classic).toHaveAttribute('aria-pressed', 'true');
    await user.click(classic);
    await waitFor(() => {
      expect(classic).toHaveAttribute('aria-pressed', 'false');
    });

    await user.click(screen.getByRole('button', { name: 'Done' }));
    expect(screen.getByRole('button', { name: 'Remove the tag Dragons' })).toBeVisible();
  });
});
