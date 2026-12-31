import type { Edition, Format, LengthChange } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

// How long an Edition is, counted in the unit of its Format: pages, chapters or minutes.

/** Where each Format keeps an Edition's Length. */
export const lengthFields = {
  physical: 'page_count',
  ebook: 'chapter_count',
  audio: 'duration_minutes',
} as const satisfies Record<Format, keyof LengthChange>;

export function isLengthUnknown(edition: Edition): boolean {
  return edition[lengthFields[edition.format]] == null;
}

/** The highest number each Format's field takes; for audio it is the minutes beside the hours. */
export const lengthMaximums = { physical: LIMITS.pages, ebook: LIMITS.chapters, audio: 59 } as const satisfies Record<Format, number>;

/** The last whole hour under the API's most minutes. */
export const MAX_HOURS = Math.floor((LIMITS.minutes - 59) / 60);

/** What the API takes for a typed Length (`hours` counts for audio only); nothing typed is no Length. */
export function typedLength(format: Format, hours: number, count: number): LengthChange | undefined {
  const total = (format === 'audio' ? hours * 60 : 0) + count;
  return total > 0 ? { [lengthFields[format]]: total } : undefined;
}

export function splitMinutes(total: number): { hours: number; minutes: number } {
  return { hours: Math.floor(total / 60), minutes: total % 60 };
}

/** The whole minutes of a timer still going, less its Pauses; never less than nothing. An ended Sitting says its own. */
export function minutesBetween(from: string, to: string | number, pausedSeconds = 0): number {
  const elapsed = new Date(to).getTime() - Date.parse(from) - pausedSeconds * 1000;
  return Math.max(0, Math.floor(elapsed / 60_000));
}
