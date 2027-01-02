// What bringing one book of an Audible export into your Library writes. The review asks it with what
// was found, and the run asks it again with what is there when the book's turn comes.

import type { OwnLibraryItem, Reading } from '@shelf/contract/model';

import { pressFor } from './take';

/** One listen through the book; a date missing is unknown. */
export interface Pass {
  started_on?: string;
  finished_on?: string;
}

const datesKey = (reading: { started_on?: string | null; finished_on?: string | null }) => `${reading.started_on ?? ''}|${reading.finished_on ?? ''}`;

/** Whether the item's Readings must be read to say which listens are missing. */
export const requiresRecorded = (passes: readonly Pass[], item: OwnLibraryItem | undefined): item is OwnLibraryItem =>
  item !== undefined && item.reading_status !== 'not_started' && passes.length > 1;

/**
 * The listens to add as Readings. A book already read is left as it is, but for a run that stopped
 * between two listens: what is recorded is then some of these, and the rest is added.
 */
function passesToAdd(passes: readonly Pass[], item: OwnLibraryItem | undefined, recorded: readonly Reading[]) {
  if (item === undefined || item.reading_status === 'not_started') return [...passes];
  if (!requiresRecorded(passes, item)) return [];
  const listened = new Set(passes.map((pass) => datesKey(pass)));
  if (recorded.some((reading) => !listened.has(datesKey(reading)))) return [];
  const held = new Set(recorded.map((reading) => datesKey(reading)));
  return passes.filter((pass) => !held.has(datesKey(pass)));
}

/** `recorded` is only looked at where [`requiresRecorded`] says so. */
export function planFor(passes: readonly Pass[], item: OwnLibraryItem | undefined, recorded: readonly Reading[] = []) {
  return {
    /** `add` it as owned, `own` the one you have otherwise, or `skip`: it is yours. */
    ownership: pressFor(item?.ownership, 'owned'),
    passes: passesToAdd(passes, item, recorded),
  };
}
