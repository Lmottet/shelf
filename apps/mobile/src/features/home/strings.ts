import type { TranslationsOf } from '@shelf/shared';

/** The home screen (namespace `home`). French is the reference: `en` has exactly its keys. */
export const fr = {
  title: 'Hexbound',
  signedInAs: 'Connecté en tant que {{name}}',
  signOut: 'Se déconnecter',
  language: {
    label: 'Langue',
    // Each language by its own name, whatever the language in use.
    names: { fr: 'Français', en: 'English' },
    notSaved: 'La langue n’a pas été enregistrée. Réessaie.',
  },
  api: {
    title: 'API',
    checking: "Vérification de l'API…",
    reachable: 'API accessible',
    unreachable: 'API inaccessible',
    build: 'Version {{sha}}',
    retry: 'Vérifier à nouveau',
  },
} as const;

export const en = {
  title: 'Hexbound',
  signedInAs: 'Signed in as {{name}}',
  signOut: 'Sign out',
  language: {
    label: 'Language',
    names: { fr: 'Français', en: 'English' },
    notSaved: 'The language wasn’t saved. Try again.',
  },
  api: {
    title: 'API',
    checking: 'Checking the API…',
    reachable: 'API reachable',
    unreachable: 'API unreachable',
    build: 'Build {{sha}}',
    retry: 'Check again',
  },
} as const satisfies TranslationsOf<typeof fr>;
