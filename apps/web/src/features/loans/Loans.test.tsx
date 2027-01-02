import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAddBorrowedItemUrl,
  getListBorrowedLoansUrl,
  getListUserNamesUrl,
  getReturnLoanUrl,
  getStartLoanUrl,
  type Loan,
  type OwnLibraryItem,
} from '@shelf/contract';

import { apiUrl, aProblem, problemResponse } from '@/test/api';
import { anItem, fakeLibrary } from '@/test/library';
import { aBorrowedLoan, aLoan, bookHandlers, loansHandlers } from '@/test/loans';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };

function fakeLoans({ own = [], borrowed = [], items = [] }: { own?: Loan[]; borrowed?: Loan[]; items?: OwnLibraryItem[] }) {
  const held = { own, borrowed };
  fakeLibrary(...items);
  server.use(...loansHandlers(held));
  return held;
}

/** The titles under one heading, in the order shown. */
const under = (heading: string) =>
  within(screen.getByRole('region', { name: heading }))
    .queryAllByRole('heading', { level: 3 })
    .map((title) => title.textContent);

describe('Loans', () => {
  it('lists what is out, longest first and unknown start last, then the history, latest return first', async () => {
    fakeLoans({
      own: [
        aLoan('Unknown start'),
        aLoan('Recent', { started_on: '2026-03-01' }),
        aLoan('Old', { started_on: '2025-01-01' }),
        aLoan('Back first', { returned_on: '2026-01-02' }),
        aLoan('From Zoe', { way: 'borrowed', other: { kind: 'name', name: 'Zoe' }, started_on: '2026-02-01' }),
      ],
      borrowed: [aBorrowedLoan('From Lou', { started_on: '2025-12-01' }), aBorrowedLoan('Back last', { returned_on: '2026-02-02' })],
    });
    renderApp('/library/loans', en);

    expect(await screen.findByRole('region', { name: 'Lent' })).toBeVisible();
    expect(under('Lent')).toEqual(['Old', 'Recent', 'Unknown start']);
    expect(under('Borrowed')).toEqual(['From Lou', 'From Zoe']);
    expect(under('History')).toEqual(['Back last', 'Back first']);
    expect(screen.getByText('Borrowed from Zoe')).toBeVisible();
  });

  it('invites to lend and to add when nothing is out, with no history', async () => {
    fakeLoans({});
    const { user } = renderApp('/library/loans', en);

    expect(await screen.findByText('Nothing lent: all your books are at home.')).toBeVisible();
    expect(screen.getByText('Nothing borrowed at the moment.')).toBeVisible();
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'History' })).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Lend a book' }));
    expect(await within(screen.getByRole('dialog')).findByText('No book to lend right now.')).toBeVisible();
  });

  it('asks before leaving with a Loan half typed', async () => {
    fakeLoans({ items: [anItem('Kindred')] });
    const namesUrl = apiUrl(getListUserNamesUrl());
    server.use(http.get(namesUrl, () => HttpResponse.json([{ id: 'marc', display_name: 'Marc' }])));
    const { user, router } = renderApp('/library/loans', en);

    await user.click(await screen.findByRole('button', { name: 'Lend a book' }));
    await user.click(await screen.findByRole('button', { name: /Kindred/ }));
    await screen.findByRole('option', { name: 'Marc' });
    await user.selectOptions(screen.getByLabelText('Lent to'), 'marc');
    void router.navigate({ to: '/library' });

    expect(await screen.findByRole('alertdialog', { name: /leave/i })).toBeVisible();
  });

  it('keeps a returned Loan where it was until the search changes', async () => {
    const loan = aLoan('Kindred', { started_on: '2026-01-05' });
    const held = fakeLoans({ own: [loan] });
    const url = apiUrl(getReturnLoanUrl(loan.id));
    server.use(
      http.post(url, () => {
        held.own = [{ ...loan, returned_on: '2026-01-20' }];
        return HttpResponse.json(held.own[0]);
      }),
    );
    const { user } = renderApp('/library/loans', en);

    await user.click(await screen.findByRole('button', { name: 'Returned: Kindred' }));

    expect(await screen.findByText('Returned on Jan 20, 2026')).toHaveFocus();
    expect(under('Lent')).toEqual(['Kindred']);
    await user.type(screen.getByRole('searchbox'), 'k');
    expect(await screen.findByRole('region', { name: 'History' })).toBeVisible();
    expect(under('History')).toEqual(['Kindred']);
  });

  it('says so where the press was when the other person had already returned it', async () => {
    const loan = aBorrowedLoan('Kindred');
    const held = fakeLoans({ borrowed: [loan] });
    const url = apiUrl(getReturnLoanUrl(loan.id));
    server.use(
      http.post(url, () => {
        held.borrowed = [{ ...loan, returned_on: '2026-01-20' }];
        return problemResponse(aProblem(409, 'loan_returned'));
      }),
    );
    const { user } = renderApp('/library/loans', en);

    await user.click(await screen.findByRole('button', { name: 'I gave it back: Kindred' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('This book has already been returned.');
    expect(screen.getByText('Returned on Jan 20, 2026')).toBeVisible();
    expect(under('Borrowed')).toEqual(['Kindred']);
  });

  it('offers to add a book a member lent you, unless you have it as owned or borrowed', async () => {
    const wished = anItem('Wished', { ownership: 'wishlist' });
    const owned = anItem('Owned');
    const fresh = aBorrowedLoan('Fresh');
    fakeLoans({
      items: [wished, owned],
      borrowed: [fresh, aBorrowedLoan('Wished', { edition: wished.edition }), aBorrowedLoan('Owned', { edition: owned.edition })],
    });
    let isSent = false;
    const url = apiUrl(getAddBorrowedItemUrl(fresh.id));
    server.use(
      http.post(url, () => {
        isSent = true;
        return HttpResponse.json(anItem('Fresh', { ownership: 'borrowed' }), { status: 201 });
      }),
    );
    const { user } = renderApp('/library/loans', en);

    expect(await screen.findByRole('button', { name: 'Add to my books: Wished' })).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Add to my books: Owned' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Add to my books: Fresh' }));

    expect(await screen.findByText('In your books')).toBeVisible();
    expect(isSent).toBe(true);
  });

  it('searches titles and people, keeps it in the address, and offers to clear', async () => {
    fakeLoans({ own: [aLoan('Kindred'), aLoan('Piranesi', { other: { kind: 'name', name: 'Zoé' } })] });
    const { user, router } = renderApp('/library/loans', en);

    await user.type(await screen.findByRole('searchbox'), 'zoe');
    await waitFor(() => {
      expect(under('Lent')).toEqual(['Piranesi']);
    });
    expect(router.state.location.search).toEqual({ q: 'zoe' });

    await user.type(screen.getByRole('searchbox'), 'zzz');
    expect(await screen.findByText('No loan matches.')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Clear search' }));
    expect(await screen.findByRole('region', { name: 'Lent' })).toBeVisible();
    expect(under('Lent')).toEqual(['Kindred', 'Piranesi']);
  });

  it('lends an owned book that is at home, to a member', async () => {
    const book = anItem('Kindred');
    const held = fakeLoans({ items: [book, anItem('Out', { lent: true }), anItem('Borrowed one', { ownership: 'borrowed' })] });
    let sent: unknown;
    const url = apiUrl(getStartLoanUrl(book.id));
    const namesUrl = apiUrl(getListUserNamesUrl());
    server.use(
      http.get(namesUrl, () => HttpResponse.json([{ id: 'marc', display_name: 'Marc' }])),
      http.post(url, async ({ request }) => {
        sent = await request.json();
        held.own = [aLoan('Kindred')];
        return HttpResponse.json(held.own[0], { status: 201 });
      }),
    );
    const { user } = renderApp('/library/loans', en);

    await user.click(await screen.findByRole('button', { name: 'Lend a book' }));
    const dialog = screen.getByRole('dialog');
    expect(await within(dialog).findByRole('button', { name: /Kindred/ })).toBeVisible();
    expect(within(dialog).queryByRole('button', { name: /Out|Borrowed one/ })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: /Kindred/ }));
    await within(dialog).findByRole('option', { name: 'Marc' });
    await user.selectOptions(within(dialog).getByLabelText('Lent to'), 'marc');
    await user.click(within(dialog).getByRole('button', { name: 'Save' }));

    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(sent).toEqual({ borrower_id: 'marc', started_on: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) as string });
    expect(screen.getByRole('button', { name: 'Lend a book' })).toHaveFocus();
  });

  it('still shows the other Loans when one of the two lists fails', async () => {
    fakeLoans({ own: [aLoan('Kindred')] });
    const url = apiUrl(getListBorrowedLoansUrl());
    server.use(http.get(url, () => problemResponse(aProblem(500, 'internal'))));
    renderApp('/library/loans', en);

    expect(await screen.findByRole('button', { name: 'Try again' })).toBeVisible();
    expect(under('Lent')).toEqual(['Kindred']);
    expect(screen.queryByText('Nothing borrowed at the moment.')).not.toBeInTheDocument();
  });

  it('still offers to lend when only the borrowed list fails', async () => {
    fakeLoans({});
    const url = apiUrl(getListBorrowedLoansUrl());
    server.use(http.get(url, () => problemResponse(aProblem(500, 'internal'))));
    renderApp('/library/loans', en);

    expect(await screen.findByRole('button', { name: 'Lend a book' })).toBeVisible();
    expect(screen.queryByText('Nothing borrowed at the moment.')).not.toBeInTheDocument();
  });

  it('keeps the list beside a book opened from it', async () => {
    const loan = aBorrowedLoan('Kindred');
    fakeLoans({ borrowed: [loan] });
    server.use(...bookHandlers(loan.edition));
    const { user, router } = renderApp('/library/loans', en);

    await user.click(await screen.findByRole('link', { name: 'Kindred' }));

    const list = await screen.findByRole('navigation', { name: 'Your list' });
    expect(within(list).getByRole('link', { name: /Kindred.*Borrowed from Lou/s })).toHaveAttribute('aria-current', 'page');
    expect(router.state.location.pathname).toBe(`/books/${loan.edition.id}`);
  });
});
