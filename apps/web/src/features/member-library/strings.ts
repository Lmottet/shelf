import type { TranslationsOf } from '@shelf/shared';

/** A member’s Library (namespace `memberLibrary`). */
export const fr = {
  title: '$t(domain:library)',
  wishlist: '$t(domain:wishlist)',
  stats: 'Statistiques',
} as const;

export const en = {
  title: '$t(domain:library)',
  wishlist: '$t(domain:wishlist)',
  stats: 'Stats',
} as const satisfies TranslationsOf<typeof fr>;
