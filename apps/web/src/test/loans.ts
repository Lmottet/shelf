import { http, HttpResponse } from 'msw';

import {
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getListBorrowedLoansUrl,
  getListOwnLoansUrl,
  getListOwnQuotesUrl,
  type BorrowedLoan,
  type Edition,
  type OwnLibraryItem,
  type OwnLoan,
  type QuoteWithEdition,
} from '@shelf/contract';

import { apiUrl } from './api';
import { anItem } from './library';

/** A Loan of one of your books, lent to Marc unless said otherwise. */
export function aLoan(title: string, changes: Partial<OwnLoan> = {}): OwnLoan {
  const item = anItem(title);
  return {
    id: `loan-${item.id}`,
    library_item_id: item.id,
    edition: item.edition,
    direction: 'lent',
    name: 'Marc',
    created_at: item.created_at,
    ...changes,
  };
}

/** A Loan in which a member, Lou unless said otherwise, lent you a book. */
export function aBorrowedLoan(title: string, changes: Partial<BorrowedLoan> = {}): BorrowedLoan {
  const item = anItem(title);
  return { id: `loan-${item.id}`, edition: item.edition, lender: { id: 'lou', display_name: 'Lou' }, ...changes };
}

/** A Quote of yours, from `item`'s book. */
export function aQuoteOf(item: OwnLibraryItem, changes: Partial<QuoteWithEdition> = {}): QuoteWithEdition {
  return {
    id: `quote-${item.id}`,
    library_item_id: item.id,
    created_at: item.created_at,
    spoiler: false,
    text: `A passage of ${item.edition.title}.`,
    edition: item.edition,
    ...changes,
  };
}

/** `GET /me/loans` and `GET /me/loans/borrowed` answer with what `held` holds when asked. */
export function loansHandlers(held: { own: OwnLoan[]; borrowed: BorrowedLoan[] }) {
  return [
    http.get(apiUrl(getListOwnLoansUrl()), () => HttpResponse.json(held.own)),
    http.get(apiUrl(getListBorrowedLoansUrl()), () => HttpResponse.json(held.borrowed)),
  ];
}

export function quotesHandler(quotes: QuoteWithEdition[]) {
  return http.get(apiUrl(getListOwnQuotesUrl()), () => HttpResponse.json(quotes));
}

/** What the page of a book you do not hold reads. */
export function bookHandlers(edition: Edition) {
  const editionUrl = apiUrl(getGetEditionUrl(edition.id));
  const holdersUrl = apiUrl(getGetEditionHoldersUrl(edition.id));
  return [
    http.get(editionUrl, () => HttpResponse.json(edition)),
    http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
  ];
}

/** Nothing lent, borrowed or quoted. */
export function quietLoansAndQuotes() {
  return [...loansHandlers({ own: [], borrowed: [] }), quotesHandler([])];
}
