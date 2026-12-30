import { addProgressEntry, createReading, updateLibraryItem, updateReading } from '@shelf/contract';
import type { NewProgressEntry, NewReading, UpdateItem, UpdateReading } from '@shelf/contract/model';

import { unwrap } from '@/libs/api';
import type { MutationDeclaration } from '@/libs/invalidation';

// The calls more than one change sends, each with what it modifies, written once. The changes differ in
// what they send, and in whether a form waits to close or a press shows at once.

interface Call {
  meta: MutationDeclaration;
  send: (...args: never[]) => Promise<unknown>;
}

export const readingAddition = {
  meta: { modifies: ['library-item', 'reading', 'edition'] },
  send: (itemId: string, reading: NewReading) => unwrap(createReading(itemId, reading)),
} satisfies Call;

export const readingChange = {
  // Ending a Reading stops its timer and may log the end of the book.
  meta: { modifies: ['library-item', 'reading', 'sitting', 'progress-entry'] },
  send: (itemId: string, readingId: string, change: UpdateReading) => unwrap(updateReading(itemId, readingId, change)),
} satisfies Call;

export const entryAddition = {
  meta: { modifies: ['progress-entry'] },
  send: (itemId: string, readingId: string, entry: NewProgressEntry) => unwrap(addProgressEntry(itemId, readingId, entry)),
} satisfies Call;

/** Ownership, rating and notes. */
export const itemChange = {
  meta: { modifies: ['library-item'] },
  send: (itemId: string, change: UpdateItem) => unwrap(updateLibraryItem(itemId, change)),
} satisfies Call;
