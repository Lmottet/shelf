import type { TranslationsOf } from '@shelf/shared';

/** The home page (namespace `home`). */
export const fr = {
  title: 'Accueil',
} as const;

export const en = {
  title: 'Home',
} as const satisfies TranslationsOf<typeof fr>;
