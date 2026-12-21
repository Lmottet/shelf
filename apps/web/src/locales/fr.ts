/** The app's own strings (namespace `common`). Shared domain terms and API errors come from @shelf/shared. */
export const fr = {
  common: {
    appName: 'Shelf',
    loading: 'Chargement…',
    home: {
      title: 'Accueil',
      placeholder: 'Votre $t(domain:library, lowercase) arrive bientôt ici.',
    },
    login: {
      intro: 'Connectez-vous pour retrouver votre $t(domain:library, lowercase).',
      signInWithGoogle: 'Se connecter avec Google',
      refused: 'Nous n’avons pas pu vous connecter.',
      googleUnavailable: 'Google est indisponible pour le moment. Réessayez dans quelques instants.',
    },
    frame: {
      navigation: 'Navigation',
      userMenu: 'Menu utilisateur : {{name}}',
      signOut: 'Se déconnecter',
      signOutFailed: 'La déconnexion a échoué. Réessayez.',
    },
    displayName: {
      title: 'Choisissez votre nom d’affichage',
      intro: 'C’est le nom que les autres utilisateurs verront.',
      label: 'Nom d’affichage',
      submit: 'Continuer',
    },
    language: {
      // Starts with the code the button shows, so its name holds the visible text (WCAG 2.5.3).
      switcher: '{{code}} (Langue : {{language}})',
      // Each language by its own name, whatever the language in use.
      names: { fr: 'Français', en: 'English' },
    },
    admin: {
      link: 'Administration',
      title: 'Administration',
      placeholder: 'Les invitations, les Tags, les suggestions de Tags, les utilisateurs et les corrections d’éditions arriveront ici.',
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
