import { z } from 'zod';

import type { OwnLibraryItem } from '@shelf/contract/model';

/** The orders a list offers, the default first. */
export const librarySorts = ['added', 'title', 'author', 'rating', 'finished'] as const;
export const wishlistSorts = ['added', 'title'] as const;
export type Sort = (typeof librarySorts)[number];

export const statuses = ['not_started', 'reading', 'finished', 'abandoned'] as const;
export const ownerships = ['owned', 'borrowed'] as const;
export const formats = ['physical', 'ebook', 'audio'] as const;

// The router reads `?q=1` as a number, and one value of a list may come alone.
const text = z.coerce.string().optional().catch(undefined);
function choices<const T extends readonly [string, ...string[]]>(values: T) {
  return z.array(z.enum(values)).optional().catch(undefined);
}

/** What the address of My library holds. A value that is not one is left out. */
export const librarySearch = z.object({
  q: text,
  sort: z.enum(librarySorts).optional().catch(undefined),
  status: choices(statuses),
  own: choices(ownerships),
  lent: z.literal(true).optional().catch(undefined),
  tags: z.array(z.string()).optional().catch(undefined),
  format: choices(formats),
});
export type Criteria = z.infer<typeof librarySearch>;

export const wishlistSearch = z.object({
  q: text,
  sort: z.enum(wishlistSorts).optional().catch(undefined),
});

/** Whether anything narrows the list. */
export function isNarrowed({ q, status, own, lent, tags, format }: Criteria): boolean {
  return Boolean(q?.trim() || status?.length || own?.length || lent || tags?.length || format?.length);
}

/** Lower case and without accents, so that "ete" finds "Été". */
function fold(value: string): string {
  return value
    .normalize('NFD')
    .replaceAll(/\p{Diacritic}/gu, '')
    .toLowerCase();
}

/** Every word typed is in the title, an Author's name or a Series' name. */
function matchesText(item: OwnLibraryItem, typed: string): boolean {
  const { title, authors, series } = item.edition;
  const haystack = fold([title, ...authors.map((author) => author.name), ...series.map((entry) => entry.name)].join('\n'));
  return fold(typed)
    .split(/\s+/)
    .every((word) => haystack.includes(word));
}

/** Each filter narrows. Within status, ownership or Format several choices widen; several Tags narrow. */
function matches(item: OwnLibraryItem, { q, status, own, lent, tags, format }: Criteria): boolean {
  return (
    (!q?.trim() || matchesText(item, q)) &&
    (!status?.length || status.includes(item.reading_status)) &&
    (!own?.length || own.some((ownership) => ownership === item.ownership)) &&
    (!lent || item.lent) &&
    (!format?.length || format.includes(item.edition.format)) &&
    (!tags?.length || tags.every((id) => item.tags.some((tag) => tag.id === id)))
  );
}

/** The day the current Reading was finished; a book being re-read, or stopped, has none. */
function finishedOn(item: OwnLibraryItem): string {
  return item.current_reading?.outcome === 'finished' ? (item.current_reading.finished_on ?? '') : '';
}

/**
 * The API gives each Author one name, so this goes by its last word; then the Author's Series in
 * position order, then the books outside one by title.
 */
function authorKey(item: OwnLibraryItem) {
  const name = item.edition.authors[0]?.name ?? '';
  const series = item.edition.series[0];
  return { surname: name.split(' ').at(-1) ?? '', name, series: series?.name ?? '', position: series?.position ?? Number.MAX_SAFE_INTEGER };
}

function compare(sort: Sort, language: string): (a: OwnLibraryItem, b: OwnLibraryItem) => number {
  const words = new Intl.Collator(language, { sensitivity: 'base', numeric: true });
  const byTitle = (a: OwnLibraryItem, b: OwnLibraryItem) => words.compare(a.edition.title, b.edition.title);
  switch (sort) {
    case 'title':
      return byTitle;
    case 'author':
      return (a, b) => {
        const x = authorKey(a);
        const y = authorKey(b);
        // No Author goes last.
        return (
          Number(x.name === '') - Number(y.name === '') ||
          words.compare(x.surname, y.surname) ||
          words.compare(x.name, y.name) ||
          Number(x.series === '') - Number(y.series === '') ||
          words.compare(x.series, y.series) ||
          x.position - y.position ||
          byTitle(a, b)
        );
      };
    case 'rating':
      return (a, b) => (b.rating ?? 0) - (a.rating ?? 0);
    case 'finished':
      // Dates are `YYYY-MM-DD`; none sorts after every date.
      return (a, b) => finishedOn(b).localeCompare(finishedOn(a));
    case 'added':
      return (a, b) => b.created_at.localeCompare(a.created_at);
  }
}

/** The items matching the criteria, in their order. `items` come oldest first, as the API sends them. */
export function select(items: readonly OwnLibraryItem[], criteria: Criteria, sort: Sort, language: string): OwnLibraryItem[] {
  // Newest first before sorting, so that ties keep "recently added".
  return items
    .toReversed()
    .filter((item) => matches(item, criteria))
    .toSorted(compare(sort, language));
}
