import type { TranslationsOf } from '@shelf/shared';

/** The page of a book (namespace `book`). */
export const fr = {
  title: 'Livre',
} as const;

export const en = {
  title: 'Book',
} as const satisfies TranslationsOf<typeof fr>;
