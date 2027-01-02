import type { SeriesRow } from '@shelf/contract/model';
import type { Language } from '@shelf/shared';

/** One book's position as printed, else its number; nothing for a book without one. */
export function positionWords({ label, position }: Readonly<{ label?: string | null; position?: number | null }>, language: Language): string {
  return label ?? (position == null ? '' : new Intl.NumberFormat(language).format(position));
}

/** A tome's position as printed, or its number; nothing for a book without one. */
export function positionOf(row: SeriesRow, language: Language): string {
  const printed = [...new Set(row.editions.map(({ label }) => label ?? '').filter((label) => label !== ''))];
  return printed.length > 0 ? printed.join(', ') : positionWords({ position: row.position }, language);
}
