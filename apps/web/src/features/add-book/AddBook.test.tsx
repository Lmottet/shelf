import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddBorrowedItemUrl,
  getAddLibraryItemUrl,
  getConfirmLookupUrl,
  getCreateEditionUrl,
  getGetEditionHoldersUrl,
  getListBorrowedLoansUrl,
  getListItemLoansUrl,
  getLookupIsbnUrl,
  getSearchAuthorsUrl,
  getSearchEditionsUrl,
  getStartLoanUrl,
  getUpdateLibraryItemUrl,
} from '@shelf/contract';
import type { BorrowedLoan, Edition, LookupResult, Ownership, OwnLibraryItem } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const urlSearchEditions = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
const urlSearchAuthors = apiUrl(getSearchAuthorsUrl({ q: '' }).replace(/\?.*/, ''));
const urlLookupIsbn = apiUrl(getLookupIsbnUrl());
const urlAddLibraryItem = apiUrl(getAddLibraryItemUrl());
const urlListBorrowedLoans = apiUrl(getListBorrowedLoansUrl());
const urlUpdateLibraryItem = apiUrl(getUpdateLibraryItemUrl(':id'));
const urlConfirmLookup = apiUrl(getConfirmLookupUrl());
const urlAddBorrowedItem = apiUrl(getAddBorrowedItemUrl('loan-1'));
const urlStartLoan = apiUrl(getStartLoanUrl(':id'));
const urlCreateEdition = apiUrl(getCreateEditionUrl());
const ISBN = '9780441478125';
const TITLE = 'The Left Hand of Darkness';

const anEdition = (title = TITLE): Edition => ({ ...anItem(title, { author: 'Ursula K. Le Guin' }).edition, isbn13: ISBN });

/** The lookup answers this, and records what it was asked. */
function lookupAnswers(result: LookupResult) {
  const asked: unknown[] = [];
  server.use(
    http.post(urlLookupIsbn, async ({ request }) => {
      asked.push(await request.json());
      return HttpResponse.json(result);
    }),
  );
  return asked;
}

const found = (edition = anEdition()): LookupResult => ({ status: 'found', edition, source: 'manual' });

/** Adds to the held library, recording what was sent. */
function addHandler(held: { items: OwnLibraryItem[] }, edition: Edition) {
  const sent: { edition_id: string; ownership: Ownership }[] = [];
  server.use(
    http.post(urlAddLibraryItem, async ({ request }) => {
      const body = (await request.json()) as { edition_id: string; ownership: Ownership };
      sent.push(body);
      const item = { ...anItem(edition.title, { ownership: body.ownership }), edition };
      held.items = [...held.items, item];
      return HttpResponse.json(item, { status: 201 });
    }),
  );
  return sent;
}

const borrowedLoans = (loans: BorrowedLoan[] = []) => http.get(urlListBorrowedLoans, () => HttpResponse.json(loans));

/** Who owns a book, and whether their copy is out. */
const anOwner = (id: string, name: string, isLent = false) => ({ user: { id, display_name: name }, library_id: id, item_id: id, lent: isLent });

/** The books and Authors Hexbound has for what is typed. */
function catalogue(editions: Edition[] = []) {
  server.use(
    http.get(urlSearchEditions, () => HttpResponse.json({ editions, more: false })),
    http.get(urlSearchAuthors, () => HttpResponse.json([])),
  );
}

const field = () => screen.getByRole('textbox', { name: 'ISBN' });
const press = (name: string) => screen.findByRole('button', { name });

describe('adding a book by ISBN', () => {
  it('looks up a complete ISBN by itself and adds with one press, ready for the next', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    const asked = lookupAnswers(found(edition));
    const sent = addHandler(held, edition);
    const { user, router } = renderApp('/library/add', en);

    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), '978-0-441-47812-5');
    expect(await screen.findByRole('heading', { name: TITLE })).toBeInTheDocument();
    expect(router.state.location.href).toBe(`/library/add?isbn=${ISBN}`);
    expect(asked).toEqual([{ isbn: ISBN }]);
    expect(sent).toEqual([]);

    await user.click(await press(`Add as owned: ${TITLE}`));

    const shelf = await screen.findByRole('region', { name: 'Just added' });
    expect(within(shelf).getByRole('link', { name: `${TITLE}, Owned` })).toHaveAttribute('href', `/books/${edition.id}`);
    expect(sent).toEqual([{ edition_id: edition.id, ownership: 'owned' }]);
    expect(field()).toHaveValue('');
    expect(field()).toHaveFocus();
    expect(router.state.location.search).toEqual({});
  });

  it('says an ISBN is not valid, under the field', async () => {
    fakeLibrary();
    const { user } = renderApp('/library/add', en);
    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), '9780441478126');
    expect(screen.getByRole('alert')).toHaveTextContent('That isn’t a valid ISBN.');
  });

  it('shows the book of the ISBN in the address', async () => {
    fakeLibrary();
    lookupAnswers(found());
    renderApp(`/library/add?isbn=${ISBN}`, en);
    expect(await screen.findByRole('heading', { name: TITLE })).toBeInTheDocument();
    expect(field()).toHaveValue(ISBN);
  });

  it.each([
    ['owned', 'You already have it.', null],
    ['wishlist', 'It’s on your wishlist.', 'Got it'],
    ['borrowed', 'You borrowed it.', 'I own it now'],
  ] as const)('says a book is already %s before anything is pressed', async (ownership, said, action) => {
    const item = { ...anItem(TITLE, { ownership }), edition: anEdition() };
    fakeLibrary(item);
    lookupAnswers(found(item.edition));
    const sent: unknown[] = [];
    server.use(
      http.patch(urlUpdateLibraryItem, async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json({ ...item, ownership: 'owned' });
      }),
    );
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    expect(await screen.findByText(said)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'See the book' })).toHaveAttribute('href', `/books/${item.edition.id}`);
    expect(screen.queryByRole('button', { name: `Add as owned: ${TITLE}` })).not.toBeInTheDocument();
    if (!action) return;
    await user.click(screen.getByRole('button', { name: action }));
    expect(await screen.findByRole('region', { name: 'Just added' })).toBeInTheDocument();
    expect(sent).toEqual([{ ownership: 'owned' }]);
  });

  it('confirms a book only Google Books knows once, and a retry only adds it', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    lookupAnswers({
      status: 'candidate',
      candidate: { isbn13: ISBN, title: TITLE, authors: ['Ursula K. Le Guin'], format: 'physical', source: 'google' },
    });
    let confirms = 0;
    server.use(
      http.post(urlConfirmLookup, () => {
        confirms += 1;
        return HttpResponse.json(edition);
      }),
      http.post(urlAddLibraryItem, () => problemResponse(aProblem(503, 'unavailable')), { once: true }),
    );
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    expect(await screen.findByRole('link', { name: 'Not this book' })).toHaveAttribute('href', `/library/add/manual?isbn=${ISBN}`);
    await user.click(await press(`Add as owned: ${TITLE}`));
    expect(await screen.findByRole('alert')).toBeInTheDocument();

    const sent = addHandler(held, edition);
    await user.click(await press(`Add as owned: ${TITLE}`));
    expect(await screen.findByRole('region', { name: 'Just added' })).toBeInTheDocument();
    expect(confirms).toBe(1);
    expect(sent).toHaveLength(1);
  });

  it('offers adding by hand for an unknown ISBN, and asks afresh on "Try again"', async () => {
    fakeLibrary();
    const asked = lookupAnswers({ status: 'not_found' });
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    await screen.findByText('We don’t know this ISBN yet.');
    const byHand = screen.getAllByRole('link', { name: 'Add it by hand' });
    expect(byHand.map((link) => link.getAttribute('href'))).toEqual([`/library/add/manual?isbn=${ISBN}`]);
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => {
      expect(asked).toEqual([{ isbn: ISBN }, { isbn: ISBN, bypass_miss_cache: true }]);
    });
  });

  it('fills the choice it came for, on both pages that add', async () => {
    fakeLibrary();
    const { user, router } = renderApp('/library/add?as=borrowed', en);

    await user.click(await screen.findByRole('link', { name: 'No ISBN? Search by title' }));

    expect(await screen.findByRole('button', { name: 'Borrowed' })).toHaveClass('bg-primary');
    expect(screen.getByRole('button', { name: 'Add as owned' })).not.toHaveClass('bg-primary');
    expect(router.state.location.search).toEqual({ as: 'borrowed' });
  });

  it('offers only "Try again" when it could not check', async () => {
    fakeLibrary();
    lookupAnswers({ status: 'unavailable' });
    renderApp(`/library/add?isbn=${ISBN}`, en);
    await screen.findByText('Couldn’t check just now.');
    expect(screen.getAllByRole('link', { name: 'No ISBN? Search by title' })).toHaveLength(1);
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument();
  });

  it('says how long to wait after too many lookups', async () => {
    fakeLibrary();
    server.use(
      http.post(urlLookupIsbn, () => {
        const response = problemResponse(aProblem(429, 'rate_limited'));
        response.headers.set('retry-after', '40');
        return response;
      }),
    );
    renderApp(`/library/add?isbn=${ISBN}`, en);
    expect(await screen.findByRole('alert')).toHaveTextContent('Too many lookups. Try again in 40 seconds.');
    expect(field()).toHaveValue(ISBN);
  });
});

describe('a borrowed book', () => {
  it('takes the Loan a member already recorded, and asks nothing', async () => {
    fakeLibrary();
    const edition = anEdition();
    lookupAnswers(found(edition));
    const item = { ...anItem(TITLE, { ownership: 'borrowed' }), edition };
    server.use(
      borrowedLoans([{ id: 'loan-1', edition, lender: { id: 'u2', display_name: 'Marc' } }]),
      http.post(urlAddBorrowedItem, () => HttpResponse.json(item, { status: 201 })),
    );
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    await user.click(await press(`Borrowed: ${TITLE}`));

    expect(await screen.findByText('Borrowed from Marc')).toBeInTheDocument();
    expect(screen.queryByRole('form', { name: `Who lent it? ${TITLE}` })).not.toBeInTheDocument();
  });

  it('asks who lent it, offering the owners who have not lent it out', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    lookupAnswers(found(edition));
    addHandler(held, edition);
    const loans: unknown[] = [];
    const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
    server.use(
      borrowedLoans(),
      http.get(holdersUrl, () => HttpResponse.json({ owners: [anOwner('u2', 'Marc'), anOwner('u3', 'Zoé', true)], others: [], same_tome: [] })),
      http.post(urlStartLoan, async ({ request }) => {
        loans.push(await request.json());
        return HttpResponse.json({}, { status: 201 });
      }),
    );
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    await user.click(await press(`Borrowed: ${TITLE}`));
    const form = await screen.findByRole('form', { name: 'Who from?' });
    // Nothing is in your Library before it is answered.
    expect(held.items).toEqual([]);
    await within(form).findByRole('option', { name: 'Marc' });
    expect(within(form).queryByRole('option', { name: 'Zoé' })).not.toBeInTheDocument();
    await user.selectOptions(within(form).getByLabelText('Lent by'), 'Marc');
    await user.click(within(form).getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('Borrowed from Marc')).toBeInTheDocument();
    expect(loans).toEqual([{ lender_id: 'u2', started_on: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) as string }]);
  });
});

describe('a Loan that is refused', () => {
  it('is said in the question, keeps the name, and adds the book once', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    lookupAnswers(found(edition));
    let adds = 0;
    let isRefused = true;
    const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
    server.use(
      borrowedLoans(),
      http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
      http.post(urlAddLibraryItem, () => {
        adds += 1;
        const item = { ...anItem(TITLE, { ownership: 'borrowed' }), edition };
        held.items = [item];
        return HttpResponse.json(item, { status: 201 });
      }),
      http.post(urlStartLoan, () => {
        if (!isRefused) return HttpResponse.json({}, { status: 201 });
        isRefused = false;
        return problemResponse(aProblem(503, 'unavailable'));
      }),
    );
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    await user.click(await press(`Borrowed: ${TITLE}`));
    const form = await screen.findByRole('form', { name: 'Who from?' });
    await user.selectOptions(within(form).getByLabelText('Lent by'), 'Someone else');
    await user.type(within(form).getByRole('textbox', { name: 'Their name' }), 'Lou');
    await user.click(within(form).getByRole('button', { name: 'Save' }));

    expect(await within(form).findByRole('alert')).toBeVisible();
    expect(within(form).getByRole('textbox', { name: 'Their name' })).toHaveValue('Lou');
    await user.click(within(form).getByRole('button', { name: 'Save' }));

    expect(await screen.findByText('Borrowed from Lou')).toBeInTheDocument();
    expect(adds).toBe(1);
  });
});

describe('adding by hand', () => {
  it('reuses the Author already there, however the name is cased and accented', async () => {
    const held = fakeLibrary();
    catalogue();
    const edition = anEdition('A Zine');
    const created: unknown[] = [];
    server.use(
      http.get(urlSearchAuthors, () => HttpResponse.json([{ id: 'a-1', name: 'Émile Zola' }])),
      http.post(urlCreateEdition, async ({ request }) => {
        created.push(await request.json());
        return HttpResponse.json(edition, { status: 201 });
      }),
    );
    addHandler(held, edition);
    const { user } = renderApp('/library/add/manual', en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'A Zine');
    await user.type(screen.getByRole('textbox', { name: 'Authors' }), 'emile  zola{Enter}');
    await user.click(screen.getByRole('button', { name: 'Wishlist: A Zine' }));

    expect(await screen.findByRole('region', { name: 'Just added' })).toBeInTheDocument();
    expect(created).toMatchObject([{ authors: [{ id: 'a-1' }] }]);
  });

  it('creates the book, adds it and returns to the field, keeping the list', async () => {
    const held = fakeLibrary();
    catalogue();
    const edition = anEdition('A Zine');
    const created: unknown[] = [];
    server.use(
      http.post(urlCreateEdition, async ({ request }) => {
        created.push(await request.json());
        return HttpResponse.json(edition, { status: 201 });
      }),
    );
    const sent = addHandler(held, edition);
    const { user, router } = renderApp('/library/add/manual', en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'A Zine');
    await user.type(screen.getByRole('textbox', { name: 'Authors' }), 'Ada{Enter}');
    await user.type(screen.getByRole('textbox', { name: 'Pages' }), '40');
    await user.click(screen.getByRole('button', { name: 'Wishlist: A Zine' }));

    expect(await screen.findByRole('region', { name: 'Just added' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/library/add');
    expect(created).toEqual([
      {
        title: 'A Zine',
        authors: [{ name: 'Ada' }],
        format: 'physical',
        isbn13: null,
        page_count: 40,
        publication_year: null,
        language: null,
        cover_url: null,
      },
    ]);
    expect(sent).toEqual([{ edition_id: edition.id, ownership: 'wishlist' }]);
  });

  it('finds an ISBN that was unknown, once its book is typed, without looking it up again', async () => {
    const held = fakeLibrary();
    catalogue();
    const edition = anEdition('A Zine');
    const asked = lookupAnswers({ status: 'not_found' });
    server.use(http.post(urlCreateEdition, () => HttpResponse.json(edition, { status: 201 })));
    addHandler(held, edition);
    const { user } = renderApp(`/library/add?isbn=${ISBN}`, en);

    await user.click(await screen.findByRole('link', { name: 'Add it by hand' }));
    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'A Zine');
    await user.type(screen.getByRole('textbox', { name: 'Authors' }), 'Ada{Enter}');
    await user.click(screen.getByRole('button', { name: 'Wishlist: A Zine' }));
    await screen.findByRole('region', { name: 'Just added' });
    await user.type(field(), ISBN);

    expect(await screen.findByRole('heading', { level: 2, name: 'A Zine' })).toBeInTheDocument();
    expect(asked).toHaveLength(1);
  });

  it('offers the book Hexbound already has, in place of the form', async () => {
    fakeLibrary();
    const edition = anEdition('A Zine');
    catalogue([edition]);
    const { user } = renderApp('/library/add/manual', en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'Zine');
    const matches = await screen.findByRole('region', { name: 'Already in Hexbound' });
    await user.click(within(matches).getByRole('button', { name: /A Zine/ }));

    expect(await press('Add as owned: A Zine')).toBeInTheDocument();
    expect(screen.queryByRole('textbox', { name: 'Title' })).not.toBeInTheDocument();
  });

  it('marks a book Hexbound has that is already yours', async () => {
    const edition = anEdition('A Zine');
    const item = { ...anItem('A Zine'), edition };
    fakeLibrary(item);
    catalogue([edition]);
    const { user } = renderApp('/library/add/manual', en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'Zine');
    const matches = await screen.findByRole('region', { name: 'Already in Hexbound' });

    expect(await within(matches).findByText('You have it')).toBeVisible();
  });

  it('says only why the last save was refused', async () => {
    fakeLibrary();
    let saves = 0;
    server.use(
      http.get(urlSearchEditions, ({ request }) =>
        new URL(request.url).searchParams.get('q') === ISBN
          ? problemResponse(aProblem(503, 'unavailable'))
          : HttpResponse.json({ editions: [], more: false }),
      ),
      http.post(urlCreateEdition, () => problemResponse((saves += 1) === 1 ? aProblem(409, 'conflict') : aProblem(503, 'unavailable'))),
    );
    const { user } = renderApp(`/library/add/manual?isbn=${ISBN}`, en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'My own');
    await user.click(screen.getByRole('button', { name: 'Add as owned: My own' }));
    await waitFor(() => {
      expect(screen.getAllByRole('alert')).toHaveLength(2);
    });
    await user.click(screen.getByRole('button', { name: 'Add as owned: My own' }));

    await waitFor(() => {
      expect(screen.getAllByRole('alert')).toHaveLength(1);
    });
  });

  it('offers the book that already has the ISBN', async () => {
    fakeLibrary();
    const edition = anEdition('A Zine');
    server.use(
      http.get(urlSearchEditions, ({ request }) =>
        HttpResponse.json({ editions: new URL(request.url).searchParams.get('q') === ISBN ? [edition] : [], more: false }),
      ),
      http.post(urlCreateEdition, () => problemResponse(aProblem(409, 'conflict'))),
    );
    const { user } = renderApp(`/library/add/manual?isbn=${ISBN}`, en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'My own');
    await user.click(screen.getByRole('button', { name: 'Add as owned: My own' }));

    expect(await screen.findByText('Hexbound already has a book with this ISBN.')).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: /A Zine/ })).toBeInTheDocument();
  });

  it('asks before leaving with something typed', async () => {
    fakeLibrary();
    catalogue();
    const { user, router } = renderApp('/library/add/manual', en);

    await user.type(await screen.findByRole('textbox', { name: 'Title' }), 'Half');
    await user.click(screen.getByRole('link', { name: 'Hexbound' }));

    expect(await screen.findByRole('alertdialog')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/library/add/manual');
  });
});

describe('the list of what was added', () => {
  it('survives a trip to adding by hand and is dropped on leaving', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    lookupAnswers(found(edition));
    addHandler(held, edition);
    const { user, router } = renderApp(`/library/add?isbn=${ISBN}`, en);
    await user.click(await press(`Add as owned: ${TITLE}`));
    await screen.findByRole('region', { name: 'Just added' });

    await user.click(screen.getByRole('link', { name: 'No ISBN? Search by title' }));
    await screen.findByRole('textbox', { name: 'Title' });
    await router.navigate({ to: '/library/add' });
    expect(await screen.findByRole('region', { name: 'Just added' })).toBeInTheDocument();

    await router.navigate({ to: '/' });
    await router.navigate({ to: '/library/add' });
    await screen.findByRole('textbox', { name: 'ISBN' });
    expect(screen.queryByRole('region', { name: 'Just added' })).not.toBeInTheDocument();
  });
});

describe('an add refused because the book got there first', () => {
  it('makes a Wishlist book owned, as pressed', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    const item = { ...anItem(TITLE, { ownership: 'wishlist' }), edition };
    const changed: unknown[] = [];
    lookupAnswers(found(edition));
    server.use(
      http.post(urlAddLibraryItem, () => {
        // Put on the Wishlist from elsewhere, after the page read your books.
        held.items = [item];
        return problemResponse(aProblem(409, 'conflict'));
      }),
      http.patch(urlUpdateLibraryItem, async ({ request }) => {
        changed.push(await request.json());
        const owned = { ...item, ownership: 'owned' as const };
        held.items = [owned];
        return HttpResponse.json(owned);
      }),
    );
    const { user } = renderApp('/library/add', en);

    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), ISBN);
    await user.click(await press(`Add as owned: ${TITLE}`));

    expect(await screen.findByRole('region', { name: 'Just added' })).toHaveTextContent(TITLE);
    expect(changed).toEqual([{ ownership: 'owned' }]);
  });
});

describe('a borrowed add refused because the book is already borrowed', () => {
  const edition = anEdition();
  const item: OwnLibraryItem = { ...anItem(TITLE, { ownership: 'borrowed' }), edition };
  const aMember = { id: 'loan-1', edition, lender: { id: 'u2', display_name: 'Marc' }, borrowed_item_id: item.id };
  const byName = { id: 'loan-2', direction: 'received', name: 'Ana' };

  const urlItemLoans = apiUrl(getListItemLoansUrl(item.id));

  it.each([
    ['a member recorded its Loan', [aMember], [], []],
    ['you recorded its Loan yourself', [], [byName], []],
    ['no Loan is recorded', [], [], ['Lou']],
  ])('when %s', async (_case, theirs, yours, recorded) => {
    const held = fakeLibrary();
    const sent: string[] = [];
    const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
    lookupAnswers(found(edition));
    catalogue();
    server.use(
      http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
      http.post(urlStartLoan, async ({ request }) => {
        sent.push(((await request.json()) as { name: string }).name);
        return HttpResponse.json({}, { status: 201 });
      }),
      http.get(urlListBorrowedLoans, () => HttpResponse.json(theirs)),
      http.get(urlItemLoans, () => HttpResponse.json(yours)),
      http.post(urlAddLibraryItem, () => {
        // Added by a press whose answer was lost.
        held.items = [item];
        return problemResponse(aProblem(409, 'conflict'));
      }),
    );
    const { user } = renderApp('/library/add', en);

    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), ISBN);
    await user.click(await press(`Borrowed: ${TITLE}`));
    const form = await screen.findByRole('form', { name: 'Who from?' });
    await user.selectOptions(within(form).getByLabelText('Lent by'), 'Someone else');
    await user.type(within(form).getByRole('textbox', { name: 'Their name' }), 'Lou');
    await user.click(within(form).getByRole('button', { name: 'Save' }));

    // Asked once: what was answered is recorded only where nothing was.
    expect(await screen.findByRole('region', { name: 'Just added' })).toHaveTextContent(TITLE);
    expect(sent).toEqual(recorded);
    expect(screen.queryByRole('combobox', { name: 'Lent by' })).not.toBeInTheDocument();
  });
});

describe('an owned add refused because the book is borrowed', () => {
  it('makes it owned, and says nothing of who had lent it', async () => {
    const held = fakeLibrary();
    const edition = anEdition();
    const item: OwnLibraryItem = { ...anItem(TITLE, { ownership: 'borrowed' }), edition };
    const theirs = [{ id: 'loan-1', edition, lender: { id: 'u2', display_name: 'Marc' }, borrowed_item_id: item.id }];
    lookupAnswers(found(edition));
    server.use(
      borrowedLoans(theirs),
      http.post(urlAddLibraryItem, () => {
        held.items = [item];
        return problemResponse(aProblem(409, 'conflict'));
      }),
      http.patch(urlUpdateLibraryItem, () => {
        const owned = { ...item, ownership: 'owned' as const };
        held.items = [owned];
        return HttpResponse.json(owned);
      }),
    );
    const { user } = renderApp('/library/add', en);

    await user.type(await screen.findByRole('textbox', { name: 'ISBN' }), ISBN);
    await user.click(await press(`Add as owned: ${TITLE}`));

    const added = await screen.findByRole('region', { name: 'Just added' });
    expect(added).toHaveTextContent('Owned');
    expect(added).not.toHaveTextContent('Marc');
  });
});
