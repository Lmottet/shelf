import type { TranslationsOf } from '@shelf/shared';

/** Your stats (namespace `stats`). */
export const fr = {
  title: 'Statistiques',
} as const;

export const en = {
  title: 'Stats',
} as const satisfies TranslationsOf<typeof fr>;
