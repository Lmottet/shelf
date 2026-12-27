import type { TranslationsOf } from '@shelf/shared';

/** Book club and a Meeting (namespace `meetings`). */
export const fr = {
  title: 'Club de lecture',
  meeting: 'Rencontre',
} as const;

export const en = {
  title: 'Book club',
  meeting: 'Meeting',
} as const satisfies TranslationsOf<typeof fr>;
