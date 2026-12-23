import type { TranslationsOf } from '@shelf/shared';

/** The Discord section of the Admin area (namespace `discord`). */
export const fr = {
  title: 'Discord',
  nav: 'Sections Discord',
  guilds: 'Guildes',
  loading: 'Chargement…',
  empty: 'Le bot n’est encore dans aucune Guilde.',
  left: 'Quittée',
} as const;

export const en = {
  title: 'Discord',
  nav: 'Discord sections',
  guilds: 'Guilds',
  loading: 'Loading…',
  empty: 'The bot is not in any Guild yet.',
  left: 'Left',
} as const satisfies TranslationsOf<typeof fr>;
