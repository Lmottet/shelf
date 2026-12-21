import type { TranslationsOf } from '@shelf/shared';

/** The Admin area and its link in the header (namespace `admin`). */
export const fr = {
  link: 'Administration',
  title: 'Administration',
  placeholder: 'Les invitations, les Tags, les suggestions de Tags, les utilisateurs et les corrections d’éditions arriveront ici.',
} as const;

export const en = {
  link: 'Admin',
  title: 'Admin',
  placeholder: 'Invitations, Tags, Tag Suggestions, Users and Edition corrections will be here.',
} as const satisfies TranslationsOf<typeof fr>;
