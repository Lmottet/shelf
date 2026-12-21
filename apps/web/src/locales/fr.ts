/** The app's own strings (namespace `common`). Shared domain terms and API errors come from @shelf/shared. */
export const fr = {
  common: {
    appName: 'Shelf',
    loading: 'Chargement…',
    home: {
      title: 'Accueil',
      placeholder: 'Votre bibliothèque arrive bientôt ici.',
    },
    notFound: {
      title: 'Page introuvable',
      description: 'Cette adresse ne correspond à aucune page.',
      backHome: 'Retour à l’accueil',
    },
  },
} as const;

/** The shape every language must have: the same keys as French, with any wording. */
export type Translations = Widen<typeof fr>;
type Widen<T> = { readonly [K in keyof T]: T[K] extends string ? string : Widen<T[K]> };
