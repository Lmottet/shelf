import type { TranslationsOf } from '@shelf/shared';

/** The profile page (namespace `profile`). */
export const fr = {
  title: 'Profil',
  language: 'Langue',
  discord: 'Discord',
  loading: 'Chargement…',
  retry: 'Réessayer',
  linkedAs: 'Lié en tant que {{name}}.',
  unlink: 'Délier',
  howToLink: 'Pour lier ton compte Discord, tape /link sur Discord.',
} as const;

export const en = {
  title: 'Profile',
  language: 'Language',
  discord: 'Discord',
  loading: 'Loading…',
  retry: 'Try again',
  linkedAs: 'Linked as {{name}}.',
  unlink: 'Unlink',
  howToLink: 'To link your Discord account, type /link on Discord.',
} as const satisfies TranslationsOf<typeof fr>;
