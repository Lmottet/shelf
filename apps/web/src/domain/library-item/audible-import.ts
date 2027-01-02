// Bringing the books of an Audible export into your Library, through the routes of Editions, items and
// Readings: there is none for the import itself.

import { useEffect, useRef, useState } from 'react';

import { useMutation } from '@tanstack/react-query';

import {
  addLibraryItem,
  createReading,
  findEditionCover,
  getEditionByAsin,
  listLibraryItems,
  listReadings,
  putEditionByAsin,
  searchEditions,
  updateLibraryItem,
} from '@shelf/contract';
import type { Edition, OwnLibraryItem } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { fold } from '@/utils/fold';

/** A book of the export, as read from it. */
export interface AudibleBook {
  asin: string;
  title: string;
  authors: string[];
  language?: string;
  duration_minutes?: number;
  series: { name: string; position: string }[];
  isBought: boolean;
  /** One for each time it was listened through; a date missing is unknown. */
  passes: { started_on?: string; finished_on?: string }[];
}

/** What Hexbound has of a book of the export. */
export interface KnownBook {
  /** The Edition of its ASIN. */
  edition?: Edition;
  /** An audio Edition that looks like it, for one with none of its ASIN. */
  suggestion?: Edition;
  item?: OwnLibraryItem;
  /** The listens that bringing it in would add as Readings. */
  toRead: AudibleBook['passes'];
}

/** Requests are this far apart, under the API's limit of 10 a second. */
const APART = 120;
/** How far two durations of one recording may be, in minutes. */
const NEAR = 5;

const wait = (milliseconds: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, milliseconds);
  });

/** Makes calls one after another, slowly enough for the API, waiting as long as it asks to. */
function pacer() {
  let last = 0;
  return async function paced<T>(call: () => Promise<T>): Promise<T> {
    for (;;) {
      await wait(Math.max(0, last + APART - Date.now()));
      last = Date.now();
      try {
        return await call();
      } catch (error) {
        if (!(error instanceof ApiError && error.status === 429)) throw error;
        await wait((error.retryAfter ?? 2) * 1000);
      }
    }
  };
}

const authorsOf = (names: readonly string[]) =>
  names
    .map((name) => fold(name))
    .toSorted((a, b) => a.localeCompare(b))
    .join('|');

// Without what some Editions add to a title that says nothing of the recording.
const bareTitle = (title: string) => fold(title).replace(/ \((?:light )?novel\)$| \(unabridged\)$|, book \d{1,4}$/, '');

/** An audio Edition to suggest as this book's recording; the User says whether it is. */
function isSameRecording(book: AudibleBook, edition: Edition) {
  if (edition.format !== 'audio' || bareTitle(edition.title) !== bareTitle(book.title)) return false;
  const theirs = edition.duration_minutes;
  const ours = book.duration_minutes;
  const apart = theirs && ours ? Math.abs(theirs - ours) : undefined;
  const isSameAuthors = authorsOf(edition.authors.map((author) => author.name)) === authorsOf(book.authors);
  // Or one Author written two ways, in two scripts: then only the very same length says it.
  return isSameAuthors ? apart === undefined || apart <= NEAR : apart !== undefined && apart <= 1;
}

type Paced = ReturnType<typeof pacer>;

/** The Edition of an ASIN, if Hexbound has one. */
async function editionOf(paced: Paced, asin: string) {
  try {
    return await paced(() => unwrap(getEditionByAsin(asin)));
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return undefined;
    throw error;
  }
}

/** Aborted once the page is left, so that no more is asked of the API from it. */
function useLeft() {
  const runningRef = useRef<AbortController>(null);
  useEffect(
    () => () => {
      runningRef.current?.abort();
    },
    [],
  );
  return () => {
    runningRef.current = new AbortController();
    return runningRef.current.signal;
  };
}

/** Editions of the book's title, or else of its title and first Author where the title alone finds too many. */
async function suggestionFor(paced: Paced, book: AudibleBook) {
  const search = async (q: string) => paced(() => unwrap(searchEditions({ q })));
  const byTitle = await search(bareTitle(book.title));
  const found = byTitle.editions.find((candidate) => isSameRecording(book, candidate));
  if (found || !byTitle.more) return found;
  const narrower = await search(`${bareTitle(book.title)} ${book.authors[0] ?? ''}`.trim());
  return narrower.editions.find((candidate) => isSameRecording(book, candidate));
}

/** Looks each book up, writing nothing, and hands each over as soon as it is known. */
export function useCheckBooks(onChecked: (known: KnownBook) => void) {
  const start = useLeft();
  return useMutation({
    meta: { modifies: [] },
    mutationFn: async (books: readonly AudibleBook[]): Promise<void> => {
      const left = start();
      const paced = pacer();
      const items = await paced(() => unwrap(listLibraryItems()));
      for (const book of books) {
        if (left.aborted) break;
        const edition = await editionOf(paced, book.asin);
        const suggestion = edition ? undefined : await suggestionFor(paced, book);
        const id = (edition ?? suggestion)?.id;
        const item = items.find((held) => held.edition.id === id);
        const toRead = item ? await readingsToAdd(paced, item, book.passes) : book.passes;
        onChecked({ edition, suggestion, item, toRead });
      }
    },
  });
}

/** A book to bring in, and the audio Edition accepted for it. */
export interface ChosenBook {
  book: AudibleBook;
  editionId?: string;
}

export interface ImportOutcome {
  added: number;
  /** Books already yours that were given their Readings. */
  read: number;
  /** Titles left as they were because a Loan of them is open. */
  onLoan: string[];
  /** The Editions brought in, or met again, that have no cover. */
  coverless: string[];
  failed: { asin: string; title: string; error: unknown }[];
}

const datesKey = (reading: { started_on?: string | null; finished_on?: string | null }) => `${reading.started_on ?? ''}|${reading.finished_on ?? ''}`;

async function readingsToAdd(paced: Paced, item: OwnLibraryItem, passes: AudibleBook['passes']) {
  if (item.reading_status === 'not_started') return passes;
  // A run that stopped between two listens left some: only then is the rest added.
  if (passes.length < 2) return [];
  const there = await paced(() => unwrap(listReadings(item.id)));
  const known = new Set(passes.map((pass) => datesKey(pass)));
  if (there.some((reading) => !known.has(datesKey(reading)))) return [];
  const held = new Set(there.map((reading) => datesKey(reading)));
  return passes.filter((pass) => !held.has(datesKey(pass)));
}

/** Brings one book in. Safe to do again. */
async function bring(paced: Paced, { book, editionId }: ChosenBook, items: OwnLibraryItem[], outcome: ImportOutcome) {
  const edition = await paced(() =>
    unwrap(
      putEditionByAsin(book.asin, {
        title: book.title,
        authors: book.authors,
        language: book.language,
        duration_minutes: book.duration_minutes,
        series: book.series.map(({ name, position }) => ({ name, position: position.trim() || undefined })),
        edition_id: editionId,
      }),
    ),
  );
  if (!edition.cover_url) outcome.coverless.push(edition.id);
  let item = items.find((held) => held.edition.id === edition.id);
  // Counted as added, not also as read.
  const isNew = item?.ownership !== 'owned';
  if (!item) {
    item = await paced(() => unwrap(addLibraryItem({ edition_id: edition.id, ownership: 'owned' })));
    items.push(item);
    outcome.added += 1;
  } else if (item.ownership !== 'owned') {
    const id = item.id;
    try {
      await paced(() => unwrap(updateLibraryItem(id, { ownership: 'owned' })));
      outcome.added += 1;
    } catch (error) {
      if (!(error instanceof ApiError && error.code === 'loan_open')) throw error;
      outcome.onLoan.push(book.title);
      // Left as it is: no Readings either.
      return;
    }
  }
  const { id } = item;
  const readings = await readingsToAdd(paced, item, book.passes);
  if (!isNew && readings.length > 0) outcome.read += 1;
  for (const pass of readings) {
    await paced(() => unwrap(createReading(id, { ...pass, outcome: 'finished' })));
  }
}

/** Brings the books in one after another: one refused does not stop the rest. */
export function useImportBooks(onProgress: (done: number) => void) {
  const start = useLeft();
  return useMutation({
    // Once, at the end, rather than after each book.
    meta: { modifies: ['library-item', 'reading', ...editionSubjects] },
    mutationFn: async (chosen: readonly ChosenBook[]) => {
      const left = start();
      const paced = pacer();
      const items = await paced(() => unwrap(listLibraryItems()));
      const outcome: ImportOutcome = { added: 0, read: 0, onLoan: [], coverless: [], failed: [] };
      for (const [index, one] of chosen.entries()) {
        // Between two books only: one begun is finished.
        if (left.aborted) break;
        try {
          await bring(paced, one, items, outcome);
        } catch (error) {
          // Signed out: nothing more would go through.
          if (error instanceof ApiError && error.status === 401) throw error;
          outcome.failed.push({ asin: one.book.asin, title: one.book.title, error });
        }
        onProgress(index + 1);
      }
      return outcome;
    },
  });
}

/** Refusals in a row after which the search is given up: the provider is likely down. */
const GIVE_UP = 3;

/**
 * Looks for the cover of each Edition, one after another. `search` answers how many now have one.
 * Those asked for while it runs wait their turn in it, so that there is only ever one.
 */
export function useFindCovers() {
  const start = useLeft();
  /** Every Edition of the search running, those looked for already included. */
  const queueRef = useRef<string[]>([]);
  const isRunningRef = useRef(false);
  const [progress, setProgress] = useState({ done: 0, total: 0 });
  const search = useMutation({
    // Once, at the end: the shelves show them then.
    meta: { modifies: ['edition'] },
    mutationFn: async () => {
      const left = start();
      const paced = pacer();
      const queue = queueRef.current;
      let found = 0;
      let refused = 0;
      try {
        // The iterator also reaches those queued meanwhile.
        for (const [index, id] of queue.entries()) {
          if (left.aborted) break;
          try {
            const edition = await paced(() => unwrap(findEditionCover(id)));
            if (edition.cover_url) found += 1;
            refused = 0;
          } catch (error) {
            refused += 1;
            if (refused === GIVE_UP) throw error;
          }
          setProgress({ done: index + 1, total: queue.length });
        }
        return found;
      } finally {
        isRunningRef.current = false;
      }
    },
  });

  const look = (editionIds: readonly string[]) => {
    if (isRunningRef.current) {
      const queue = queueRef.current;
      queue.push(...editionIds.filter((id) => !queue.includes(id)));
      setProgress((held) => ({ ...held, total: queue.length }));
      return;
    }
    isRunningRef.current = true;
    queueRef.current = [...editionIds];
    setProgress({ done: 0, total: editionIds.length });
    search.mutate();
  };

  return { search, ...progress, look };
}
