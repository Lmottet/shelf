import type { TranslationsOf } from '@shelf/shared';

/** The page of a Series (namespace `series`). */
export const fr = {
  title: 'Série',
} as const;

export const en = {
  title: 'Series',
} as const satisfies TranslationsOf<typeof fr>;
