import { z } from 'zod/mini';

import type { QuoteWithEdition } from '@shelf/contract/model';

import { hasWords } from '@/utils/match-words';
import { lenient, textParam } from '@/utils/search-param';

/** The orders the list offers, the default first. */
export const quoteSorts = ['newest', 'book'] as const;
export type QuoteSort = (typeof quoteSorts)[number];

/** What the address of Quotes holds. */
export const quotesSearch = z.object({ q: textParam, sort: lenient(z.enum(quoteSorts)) });

/** The search is over the passage, your comment, the title and the Authors. */
export function searchQuotes(quotes: readonly QuoteWithEdition[], typed: string): readonly QuoteWithEdition[] {
  const isMatch = ({ text, comment, edition }: QuoteWithEdition) =>
    hasWords(typed, [text, comment ?? '', edition.title, ...edition.authors.map((author) => author.name)]);
  return typed.trim() ? quotes.filter((quote) => isMatch(quote)) : quotes;
}

/** Pages, then chapters, then Quotes that say neither. */
function place({ location }: QuoteWithEdition): [number, number] {
  return location ? [location.kind === 'page' ? 0 : 1, location.number] : [2, 0];
}

/** `newest` is the order the API answers in. */
export function sortQuotes(quotes: readonly QuoteWithEdition[], sort: QuoteSort, language: string): readonly QuoteWithEdition[] {
  if (sort === 'newest') return quotes;
  const words = new Intl.Collator(language, { sensitivity: 'base', numeric: true });
  return quotes.toSorted((a, b) => {
    const [kindA, numberA] = place(a);
    const [kindB, numberB] = place(b);
    // Two Editions of one title stay apart.
    return words.compare(a.edition.title, b.edition.title) || a.edition.id.localeCompare(b.edition.id) || kindA - kindB || numberA - numberB;
  });
}
