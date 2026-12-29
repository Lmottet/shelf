import type { SeriesRow } from '@shelf/contract/model';
import type { Language } from '@shelf/shared';

/** The languages a Series has books in, by their codes. */
export function languagesOf(rows: readonly SeriesRow[]): string[] {
  return [...new Set(rows.flatMap((row) => row.editions.flatMap(({ edition }) => edition.language ?? [])))];
}

/** The tomes with a book in `language`; a book whose language is unknown is hidden by any. */
export function inLanguage(rows: readonly SeriesRow[], language: string | undefined): readonly SeriesRow[] {
  if (language === undefined) return rows;
  return rows.flatMap((row) => {
    const editions = row.editions.filter(({ edition }) => edition.language === language);
    return editions.length > 0 ? [{ ...row, editions }] : [];
  });
}

/** A tome's position as printed, or its number; nothing for a book without one. */
export function positionOf(row: SeriesRow, language: Language): string {
  const printed = [...new Set(row.editions.flatMap(({ label }) => label || []))];
  if (printed.length > 0) return printed.join(', ');
  return row.position == null ? '' : new Intl.NumberFormat(language).format(row.position);
}
