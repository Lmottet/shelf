import type { TranslationsOf } from '@shelf/shared';

/** The group (namespace `group`). */
export const fr = {
  title: 'Le groupe',
} as const;

export const en = {
  title: 'The group',
} as const satisfies TranslationsOf<typeof fr>;
