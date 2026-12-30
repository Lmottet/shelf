import { useMemo, useSyncExternalStore } from 'react';

import { useRouteContext } from '@tanstack/react-router';

import { z } from 'zod/mini';

import type { Ownership } from '@shelf/contract/model';

import { intentParam, useIntent } from './intent';

// The books scanned and not yet added, kept on this device so that a reload or a closed tab loses
// nothing. One list per account, and signing out leaves it.

// A choice this can't read is dropped, not the list with it.
const choiceSchema = z.catch(z.optional(z.enum(['owned', 'wishlist', 'borrowed'])), undefined);
const scannedSchema = z.object({ isbn: z.string(), as: choiceSchema });
// `as` is what was picked on the list; `startedAs`, the `?as=` of the page its first book was scanned on.
const listSchema = z.object({ books: z.array(scannedSchema), as: choiceSchema, startedAs: intentParam });

type SavedList = z.infer<typeof listSchema>;

/** A scanned book, with how it is chosen: its own choice, else the list's. */
export interface ScannedBook {
  isbn: string;
  as: Ownership;
}

const listeners = new Set<() => void>();
/** What storage refused to keep, held for as long as the page is open. */
const unsaved = new Map<string, string>();

function read(key: string): string | null {
  const held = unsaved.get(key);
  if (held !== undefined) return held;
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function parse(raw: string | null): SavedList {
  try {
    return listSchema.safeParse(JSON.parse(raw ?? 'null')).data ?? { books: [] };
  } catch {
    return { books: [] };
  }
}

function write(key: string, list: SavedList) {
  // An empty list has no choice to keep: the next pile starts from what the page was opened for.
  const raw = JSON.stringify(list.books.length > 0 ? list : { books: [] });
  try {
    localStorage.setItem(key, raw);
    unsaved.delete(key);
  } catch {
    unsaved.set(key, raw);
  }
  for (const listener of listeners) listener();
}

/** This tab's changes and, through `storage`, another's. */
function subscribe(listener: () => void) {
  listeners.add(listener);
  addEventListener('storage', listener);
  return () => {
    listeners.delete(listener);
    removeEventListener('storage', listener);
  };
}

/**
 * The scan list, newest first. A change is written at once, so that one made after the page was left
 * (a press still adding) is not lost.
 *
 * It has one choice for all its books, and each book can have its own instead. The list's is the one
 * picked on it, else the `?as=` of the page, else the one it was started with, else owned.
 */
export function useScanList() {
  const { me } = useRouteContext({ from: '/_authenticated' });
  const intent = useIntent();
  const key = `shelf.scans.${me.id}`;
  const raw = useSyncExternalStore(subscribe, () => read(key));
  const list = useMemo(() => parse(raw), [raw]);
  // Read afresh: `list` may be from before the last change.
  const current = () => parse(read(key));
  const choiceOf = (held: SavedList): Ownership => held.as ?? intent ?? held.startedAs ?? 'owned';
  const choice = choiceOf(list);

  return {
    books: list.books.map(({ isbn, as = choice }): ScannedBook => ({ isbn, as })),
    choice,
    /** Whether the book is new to the list. One already there stays as it is. */
    keep: (isbn: string) => {
      const held = current();
      if (held.books.some((book) => book.isbn === isbn)) return false;
      // The page's is saved with the first book, so that it survives a return by another way in.
      write(key, { ...held, books: [{ isbn }, ...held.books], startedAs: held.books.length > 0 ? held.startedAs : intent });
      return true;
    },
    choose: (as: Ownership) => {
      write(key, { ...current(), as });
    },
    /** One book's own choice. Choosing the list's makes it follow the list again. */
    chooseFor: (isbn: string, as: Ownership) => {
      const held = current();
      const own = as === choiceOf(held) ? undefined : as;
      write(key, { ...held, books: held.books.map((book) => (book.isbn === isbn ? { isbn, as: own } : book)) });
    },
    remove: (isbn: string) => {
      const held = current();
      write(key, { ...held, books: held.books.filter((book) => book.isbn !== isbn) });
    },
    clear: () => {
      write(key, { books: [] });
    },
  };
}
