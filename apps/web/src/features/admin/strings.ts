import type { TranslationsOf } from '@shelf/shared';

/** The Admin area and its link in the header (namespace `admin`). */
export const fr = {
  link: 'Administration',
  title: 'Administration',
  placeholder: 'Les invitations, les tags, les suggestions de tags, les utilisateurs et les corrections d’éditions arriveront ici.',
} as const;

export const en = {
  link: 'Admin',
  title: 'Admin',
  placeholder: 'Invitations, tags, tag suggestions, users and edition corrections will be here.',
} as const satisfies TranslationsOf<typeof fr>;
