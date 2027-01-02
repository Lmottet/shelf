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
import type { Edition, OwnLibraryItem, Reading } from '@shelf/contract/model';
import { ApiError } from '@shelf/shared';

import { authorKey, bareTitle, unnumbered, volumeIn } from '@/domain/edition/same-book';
import { unwrap } from '@/libs/api';
import { editionSubjects } from '@/libs/invalidation';
import { fold } from '@/utils/fold';

import { planFor, requiresRecorded, type Pass } from './import-plan';

/** A book of the export, as read from it. */
export interface AudibleBook {
  asin: string;
  title: string;
  authors: string[];
  language?: string;
  duration_minutes?: number;
  series: { name: string; position: string }[];
  isBought: boolean;
  /** One for each time it was listened through. */
  passes: Pass[];
}

/** What Hexbound has of a book of the export. */
export interface KnownBook {
  /** The Edition of its ASIN. */
  edition?: Edition;
  /** An audio Edition that looks like it, for one with none of its ASIN. */
  suggestion?: Edition;
  item?: OwnLibraryItem;
  /** The item's Readings, where the plan needs them. */
  recorded?: Reading[];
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
    .map((name) => authorKey(name))
    .toSorted((a, b) => a.localeCompare(b))
    .join('|');

const titleOf = (title: string) => fold(unnumbered(bareTitle(title)));

/** The volumes a book says it is: the one in its title, or else its places in its Series. */
function volumesOf(title: string, positions: readonly (string | number | null | undefined)[]) {
  const said = volumeIn(title);
  if (said !== undefined) return [said];
  const numbers: number[] = [];
  for (const position of positions) {
    if (typeof position === 'number' || position?.trim()) numbers.push(Number(position));
  }
  return numbers;
}

/**
 * Whether the two say they are different volumes of a Series, whose titles read alike without their
 * numbers. By their places in a Series they share, or else by what either says of itself.
 */
function isAnotherVolume(book: AudibleBook, edition: Edition) {
  const shared: boolean[] = [];
  for (const { name, position } of book.series) {
    const theirs = edition.series.find((series) => fold(series.name) === fold(name))?.position;
    if (typeof theirs === 'number' && position.trim()) shared.push(Number(position) === theirs);
  }
  if (shared.length > 0) return !shared.includes(true);

  const ours = volumesOf(
    book.title,
    book.series.map(({ position }) => position),
  );
  const theirs = volumesOf(
    edition.title,
    edition.series.map(({ position }) => position),
  );
  return ours.length > 0 && theirs.length > 0 && ours.every((number) => !theirs.includes(number));
}

/** An audio Edition to suggest as this book's recording; the User says whether it is. */
function isSameRecording(book: AudibleBook, edition: Edition) {
  const isAlike = edition.format === 'audio' && titleOf(edition.title) === titleOf(book.title);
  if (!isAlike || isAnotherVolume(book, edition)) return false;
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
  // Searched for as written: the search keeps what comparing drops, such as apostrophes.
  const title = unnumbered(bareTitle(book.title));
  const byTitle = await search(title);
  const found = byTitle.editions.find((candidate) => isSameRecording(book, candidate));
  if (found || !byTitle.more) return found;
  const narrower = await search(`${title} ${book.authors[0] ?? ''}`.trim());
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
        onChecked({ edition, suggestion, item, recorded: await recordedFor(paced, book, item) });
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

/** The Readings the plan of this book needs to be told of. */
async function recordedFor(paced: Paced, { passes }: AudibleBook, item: OwnLibraryItem | undefined) {
  return requiresRecorded(passes, item) ? paced(() => unwrap(listReadings(item.id))) : undefined;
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
  const { ownership } = planFor(book.passes, item);
  if (!item) {
    item = await paced(() => unwrap(addLibraryItem({ edition_id: edition.id, ownership: 'owned' })));
    items.push(item);
    outcome.added += 1;
  } else if (ownership === 'own') {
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
  const { passes } = planFor(book.passes, item, await recordedFor(paced, book, item));
  // Counted as added, not also as read.
  if (ownership === 'skip' && passes.length > 0) outcome.read += 1;
  for (const pass of passes) {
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
