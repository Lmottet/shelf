import { z } from 'zod';

import { Format, Ownership, ReadingStatus, type OwnLibraryItem, type Tag } from '@shelf/contract/model';

import { fold } from '@/utils/fold';

export type ListName = 'library' | 'wishlist';

/** The orders a list offers, the default first. */
export const librarySorts = ['added', 'title', 'author', 'rating', 'finished'] as const;
export const wishlistSorts = ['added', 'title'] as const;
export type Sort = (typeof librarySorts)[number];

export const statuses = Object.values(ReadingStatus);
export const ownerships = [Ownership.owned, Ownership.borrowed] as const;
export const formats = Object.values(Format);

// The router reads `?q=1` as a number, and one value of a list may come alone.
const text = z.coerce.string().optional().catch(undefined);

/** Those of the values given, one alone or several, that are choices; none is as if left out. */
function choices<T extends string>(values: readonly T[]) {
  return z
    .unknown()
    .transform((given) => {
      const picked = values.filter((value) => [given].flat().includes(value));
      return picked.length > 0 ? picked : undefined;
    })
    .optional();
}

const ids = z
  .unknown()
  .transform((given) => {
    const picked = [given].flat().filter((one) => typeof one === 'string');
    return picked.length > 0 ? picked : undefined;
  })
  .optional();

/** What the address of My library holds. A value that is not one is left out. */
export const librarySearch = z.object({
  q: text,
  sort: z.enum(librarySorts).optional().catch(undefined),
  status: choices(statuses),
  own: choices(ownerships),
  lent: z.literal(true).optional().catch(undefined),
  tags: ids,
  format: choices(formats),
});
export type Criteria = z.infer<typeof librarySearch>;

export const wishlistSearch = z.object({
  q: text,
  sort: z.enum(wishlistSorts).optional().catch(undefined),
});

/** Every filter left out. The search text is not one. */
export const noFilters = { status: undefined, own: undefined, lent: undefined, tags: undefined, format: undefined } satisfies Criteria;

function isPicked(values?: readonly unknown[]): boolean {
  return values !== undefined && values.length > 0;
}

/** Whether anything narrows the list. */
export function isNarrowed({ q, status, own, lent, tags, format }: Criteria): boolean {
  return [Boolean(q?.trim()), isPicked(status), isPicked(own), lent === true, isPicked(tags), isPicked(format)].some(Boolean);
}

/** Every word typed is in the title, an Author's name or a Series' name. */
function isTextMatch(item: OwnLibraryItem, typed: string): boolean {
  const { title, authors, series } = item.edition;
  const haystack = fold([title, ...authors.map((author) => author.name), ...series.map((entry) => entry.name)].join('\n'));
  // Dots separate like spaces, so that "j.k." finds "J. K.".
  return fold(typed)
    .split(/[\s.]+/)
    .every((word) => haystack.includes(word));
}

/** Each filter narrows. Within status, ownership or Format several choices widen; several Tags narrow. */
function isMatch(item: OwnLibraryItem, { q, status, own, lent, tags, format }: Criteria): boolean {
  return (
    (!q?.trim() || isTextMatch(item, q)) &&
    (!status?.length || status.includes(item.reading_status)) &&
    (!own?.length || own.some((ownership) => ownership === item.ownership)) &&
    (!lent || item.lent) &&
    (!format?.length || format.includes(item.edition.format)) &&
    (!tags?.length || tags.every((id) => item.tags.some((tag) => tag.id === id)))
  );
}

/** The Tags on these books, each once, by name. */
export function tagsOn(items: readonly OwnLibraryItem[], language: string): Tag[] {
  const tags = Object.fromEntries(items.flatMap((item) => item.tags).map((tag) => [tag.id, tag]));
  return Object.values(tags).toSorted((a, b) => a.name.localeCompare(b.name, language));
}

/** The day the current Reading was finished; a book being re-read, or stopped, has none. */
export function finishedOn(item: OwnLibraryItem): string {
  return item.current_reading?.outcome === 'finished' ? (item.current_reading.finished_on ?? '') : '';
}

/**
 * The first Author each Series is filed under: the one most of its books here name first, else that
 * of the earliest, so that one volume credited to someone else stays with the rest.
 */
function seriesAuthors(items: readonly OwnLibraryItem[]): ReadonlyMap<string, string> {
  const counts = new Map<string, Map<string, { books: number; earliest: number }>>();
  for (const { edition } of items) {
    const name = edition.authors[0]?.name;
    const series = edition.series[0];
    if (!name || !series) continue;
    const names = counts.get(series.series_id) ?? new Map<string, { books: number; earliest: number }>();
    const seen = names.get(name) ?? { books: 0, earliest: Number.MAX_SAFE_INTEGER };
    names.set(name, { books: seen.books + 1, earliest: Math.min(seen.earliest, series.position ?? Number.MAX_SAFE_INTEGER) });
    counts.set(series.series_id, names);
  }
  return new Map(
    [...counts].map(([id, names]) => {
      const [first] = [...names].toSorted(([, a], [, b]) => b.books - a.books || a.earliest - b.earliest);
      return [id, first?.[0] ?? ''];
    }),
  );
}

/**
 * The API gives each Author one name, so this goes by its last word; then the Author's Series in
 * position order, then the books outside one by title.
 */
function authorKey(item: OwnLibraryItem, filedUnder: ReadonlyMap<string, string>) {
  const series = item.edition.series[0];
  const name = (series && filedUnder.get(series.series_id)) ?? item.edition.authors[0]?.name ?? '';
  return { surname: name.split(' ').at(-1) ?? '', name, series: series?.name ?? '', position: series?.position ?? Number.MAX_SAFE_INTEGER };
}

function compare(sort: Sort, language: string, filedUnder: ReadonlyMap<string, string>): (a: OwnLibraryItem, b: OwnLibraryItem) => number {
  const words = new Intl.Collator(language, { sensitivity: 'base', numeric: true });
  const byTitle = (a: OwnLibraryItem, b: OwnLibraryItem) => words.compare(a.edition.title, b.edition.title);
  switch (sort) {
    case 'title':
      return byTitle;
    case 'author':
      return (a, b) => {
        const x = authorKey(a, filedUnder);
        const y = authorKey(b, filedUnder);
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
    .filter((item) => isMatch(item, criteria))
    .toSorted(compare(sort, language, seriesAuthors(items)));
}

/** `ids` with each held one back at the place it had, whether or not it still matches. */
export function holdInPlace(ids: readonly string[], places: ReadonlyMap<string, number>): string[] {
  const placed = ids.filter((id) => !places.has(id));
  const inOrder = [...places].toSorted(([, a], [, b]) => a - b);
  for (const [id, place] of inOrder) placed.splice(place, 0, id);
  return placed;
}
