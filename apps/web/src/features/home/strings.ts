import type { TranslationsOf } from '@shelf/shared';

/** The home page (namespace `home`). */
export const fr = {
  title: 'Accueil',
  placeholder: 'Votre $t(domain:library, lowercase) arrive bientôt ici.',
} as const;

export const en = {
  title: 'Home',
  placeholder: 'Your $t(domain:library) will be here soon.',
} as const satisfies TranslationsOf<typeof fr>;
