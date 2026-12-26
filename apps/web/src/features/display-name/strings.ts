import type { TranslationsOf } from '@shelf/shared';

/** The display-name step (namespace `displayName`). Its error messages are shared (`errors:displayName`). */
export const fr = {
  title: 'Choisis ton nom d’affichage',
  intro: 'C’est le nom que le groupe verra.',
  label: 'Nom d’affichage',
  submit: 'Continuer',
} as const;

export const en = {
  title: 'Choose your display name',
  intro: 'This is the name the group will see.',
  label: 'Display name',
  submit: 'Continue',
} as const satisfies TranslationsOf<typeof fr>;
