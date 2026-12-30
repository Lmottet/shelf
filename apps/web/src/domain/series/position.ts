import type { SeriesRow } from '@shelf/contract/model';
import type { Language } from '@shelf/shared';

/** A tome's position as printed, or its number; nothing for a book without one. */
export function positionOf(row: SeriesRow, language: Language): string {
  const printed = [...new Set(row.editions.map(({ label }) => label ?? '').filter((label) => label !== ''))];
  if (printed.length > 0) return printed.join(', ');
  return row.position == null ? '' : new Intl.NumberFormat(language).format(row.position);
}
