import type { OwnLibraryItem, UpdateReading } from '@shelf/contract/model';

import { today } from './item';

/** What ends the Reading in progress today: the book was finished, or it was stopped. */
export const endedToday = (outcome: 'finished' | 'abandoned'): UpdateReading => ({ finished_on: today(), outcome });

/** What takes back a Finish or a Stop: without its finish date, the Reading is in progress again. */
export const resumed: UpdateReading = { finished_on: null };

/** The last day something was recorded on a book's current Reading. */
function lastDay(item: OwnLibraryItem): string {
  const { current_reading: reading, progress } = item;
  return [progress?.on, reading?.started_on, reading?.finished_on].reduce<string>((last, day) => (day && day > last ? day : last), '');
}

/**
 * The most recently logged, started or finished first. The API keeps days, not times, so books of
 * one day go by start date, then title.
 */
export function byLastRecorded(a: OwnLibraryItem, b: OwnLibraryItem): number {
  return (
    lastDay(b).localeCompare(lastDay(a)) ||
    (b.current_reading?.started_on ?? '').localeCompare(a.current_reading?.started_on ?? '') ||
    a.edition.title.localeCompare(b.edition.title)
  );
}

/** Whether a day, `YYYY-MM-DD`, is today or yesterday: what a quiet line is about. */
export function isRecent(day: string | null | undefined): boolean {
  if (!day) return false;
  const now = today();
  const yesterday = new Date(Date.parse(now) - 86_400_000).toISOString().slice(0, 10);
  return day === now || day === yesterday;
}
