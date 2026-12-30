import type { SeriesRow } from '@shelf/contract/model';

/** The languages a Series has books in, by their codes. */
export function languagesOf(rows: readonly SeriesRow[]): string[] {
  return [...new Set(rows.flatMap((row) => row.editions.flatMap(({ edition }) => edition.language ?? [])))];
}

/** The tomes with a book in `language`; a book whose language is unknown is hidden by any. */
export function inLanguage(rows: readonly SeriesRow[], language: string | undefined): readonly SeriesRow[] {
  return language === undefined
    ? rows
    : rows
        .map((row) => ({ ...row, editions: row.editions.filter(({ edition }) => edition.language === language) }))
        .filter((row) => row.editions.length > 0);
}
