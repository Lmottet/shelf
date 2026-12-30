import type { AuthorRef, EditionCard, Series } from '@shelf/contract/model';

import { authorNames } from '@/domain/edition/author-names';

/** A book, a Series or an Author that something points to, as the picker lists it. */
export type ChosenReference =
  | { kind: 'edition'; id: string; name: string; authors: string; coverUrl?: string | null; edition: EditionCard }
  | { kind: 'series'; id: string; name: string }
  | { kind: 'author'; id: string; name: string };

export type BookOrSeries = Exclude<ChosenReference, { kind: 'author' }>;

export const chosenBook = (edition: EditionCard) => ({
  kind: 'edition' as const,
  id: edition.id,
  name: edition.title,
  authors: authorNames(edition.authors),
  coverUrl: edition.cover_url,
  edition,
});

export const chosenSeries = ({ id, name }: Series) => ({ kind: 'series' as const, id, name });

export const chosenAuthor = ({ id, name }: AuthorRef) => ({ kind: 'author' as const, id, name });
