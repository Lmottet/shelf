import type { TranslationsOf } from '@shelf/shared';

/** The display-name step (namespace `displayName`). Its error messages are shared (`errors:displayName`). French is the reference: `en` has exactly its keys. */
export const fr = {
  title: 'Choisissez un nom d’affichage',
  description: 'Les autres Utilisateurs verront ce nom. Vous pouvez garder votre nom Google ou en choisir un autre.',
  label: 'Nom d’affichage',
  save: 'Continuer',
  saving: 'Enregistrement…',
  signOut: 'Se déconnecter',
} as const;

export const en = {
  title: 'Choose a display name',
  description: 'Other Users will see this name. You can accept your Google name or pick another.',
  label: 'Display name',
  save: 'Continue',
  saving: 'Saving…',
  signOut: 'Sign out',
} as const satisfies TranslationsOf<typeof fr>;
