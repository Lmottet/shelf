import { http, HttpResponse } from 'msw';

import {
  getListItemQuotesUrl,
  getListLibrariesUrl,
  getListLibraryItemsUrl,
  type Format,
  type Ownership,
  type OwnLibraryItem,
  type Quote,
  type Reading,
  type SeriesMembership,
} from '@shelf/contract';

import { aMe, apiUrl, meHandler } from './api';
import { aLibrary, itemLoansUrl, ownLibraryId } from './member-library';
import { server } from './server';

interface ItemOptions {
  author?: string;
  series?: SeriesMembership[];
  tags?: string[];
  format?: Format;
  ownership?: Ownership;
  rating?: number | null;
  /** The day its Reading was finished. */
  finished?: string;
  reading?: boolean;
  lent?: boolean;
  pages?: number | null;
}

const made = { count: 0 };

/** One of your Library Items as the API returns it, each added after the one before. */
export function anItem(title: string, options: ItemOptions = {}): OwnLibraryItem {
  made.count += 1;
  const id = `01936f7e-0000-7000-8000-${String(made.count).padStart(12, '0')}`;
  const { finished, reading } = options;
  let current: OwnLibraryItem['current_reading'] = null;
  if (finished) current = { id: `${id}-r`, outcome: 'finished', finished_on: finished };
  else if (reading) current = { id: `${id}-r` };
  let status: OwnLibraryItem['reading_status'] = 'not_started';
  if (current) status = finished ? 'finished' : 'reading';
  return {
    id,
    created_at: new Date(Date.UTC(2026, 0, 1, 0, made.count)).toISOString(),
    ownership: options.ownership ?? 'owned',
    lent: options.lent ?? false,
    rating: options.rating ?? null,
    notes: null,
    tags: (options.tags ?? []).map((name) => ({ id: name, name, color: '#000000', is_mood: false, is_spoiler: false })),
    reading_status: status,
    current_reading: current,
    edition: {
      id: `edition-${id}`,
      title,
      authors: options.author ? [{ id: options.author, name: options.author }] : [],
      series: options.series ?? [],
      format: options.format ?? 'physical',
      page_count: options.pages === undefined ? 300 : options.pages,
      admin_locked: false,
      is_manual: false,
      from_audible: false,
      source: 'manual',
    },
  };
}

/** A Reading of an item, in progress unless said otherwise. */
export function aReading(item: OwnLibraryItem, changes: Partial<Reading> = {}): Reading {
  return { id: `${item.id}-r`, library_item_id: item.id, created_at: item.created_at, ...changes };
}

/** A Quote copied from an item. */
export function aQuote(item: OwnLibraryItem): Quote {
  return { id: `${item.id}-q`, library_item_id: item.id, created_at: item.created_at, spoiler: false, text: 'A passage.' };
}

/** `GET /me/library/items` answers with what `items` holds when it is asked. */
export function itemsHandler(items: () => OwnLibraryItem[] = () => []) {
  return http.get(apiUrl(getListLibraryItemsUrl()), () => HttpResponse.json(items()));
}

/** The library of a User reading in English, held in memory: change `items` to change what it answers. */
const ownLibrary = aLibrary('Ada', { id: ownLibraryId, is_own: true });
/** The list that says which Library is yours. */
const ownLibrariesHandler = http.get(apiUrl(getListLibrariesUrl()), () => HttpResponse.json([ownLibrary]));

export function fakeLibrary(...items: OwnLibraryItem[]) {
  const held = { items };
  server.use(
    meHandler(aMe({ language: 'en' })),
    itemsHandler(() => held.items),
    ownLibrariesHandler,
  );
  return held;
}

/** No Quote and no Loan, unless some Quotes are given. */
export function quotesAndLoans(book: OwnLibraryItem, quotes: Quote[] = []) {
  const quotesUrl = apiUrl(getListItemQuotesUrl(book.id));
  const loansUrl = apiUrl(itemLoansUrl(book.id));
  return [http.get(quotesUrl, () => HttpResponse.json(quotes)), http.get(loansUrl, () => HttpResponse.json([]))];
}
