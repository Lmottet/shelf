import type { TranslationsOf } from '@shelf/shared';

/** The screen shown when one crashed (namespace `crash`), worded as on the web. */
export const fr = {
  title: 'Quelque chose n’a pas marché',
  description: 'Cet écran n’a pas pu s’afficher.',
  retry: 'Réessayer',
} as const;

export const en = {
  title: 'Something went wrong',
  description: 'This screen could not be shown.',
  retry: 'Try again',
} as const satisfies TranslationsOf<typeof fr>;
