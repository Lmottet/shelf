import type { TranslationsOf } from '@shelf/shared';

/** The page of an Author (namespace `author`). */
export const fr = {
  title: 'Auteur',
} as const;

export const en = {
  title: 'Author',
} as const satisfies TranslationsOf<typeof fr>;
