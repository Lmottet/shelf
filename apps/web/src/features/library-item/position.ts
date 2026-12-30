import type { Edition, Format, ProgressUnit } from '@shelf/contract/model';

import { MAX_HOURS, splitMinutes } from '@/domain/library-item/length';

/** The unit a book's Format is logged in. */
export const unitOf = { physical: 'page', ebook: 'chapter', audio: 'remaining_minutes' } as const satisfies Record<Format, ProgressUnit>;

/** What is in the position fields: a number, or hours and minutes for the time left. */
export interface Typed {
  hours: string;
  count: string;
}

/** A position as the fields show it; empty for none. */
export function typedOf(unit: ProgressUnit, position: number | null | undefined): Typed {
  if (position == null) return { hours: '', count: '' };
  if (unit !== 'remaining_minutes') return { hours: '', count: String(position) };
  const { hours, minutes } = splitMinutes(position);
  return { hours: String(hours), count: String(minutes) };
}

const isWhole = (typed: string, max: number) => /^\d+$/.test(typed) && Number(typed) <= max;

/** The position the API takes, or nothing when what was typed is no number. */
export function positionTyped(unit: ProgressUnit, { hours, count }: Typed): number | null {
  if (unit !== 'remaining_minutes') return isWhole(count, Number.MAX_SAFE_INTEGER) ? Number(count) : null;
  if (!hours && !count) return null;
  return isWhole(hours || '0', MAX_HOURS) && isWhole(count || '0', 59) ? Number(hours) * 60 + Number(count) : null;
}

/** Whether a position says the last page or chapter is reached, or no time is left. */
export function isAtEnd(edition: Edition, { unit, position }: { unit: ProgressUnit; position: number }): boolean {
  if (unit === 'remaining_minutes') return position === 0;
  const length = unit === 'page' ? edition.page_count : edition.chapter_count;
  return length != null && position >= length;
}
