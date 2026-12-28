import { NNBSP, type TranslationsOf } from '@shelf/shared';

/** The app frame's strings (namespace `app`): header and navigation, loading, language switcher, not found. */
export const fr = {
  appName: 'Hexbound',
  loading: 'Chargement…',
  retry: 'Réessayer',
  beside: { list: 'Ta liste', fullView: 'Vue complète', back: 'Retour' },
  frame: {
    navigation: 'Navigation',
    places: { home: 'Accueil', library: 'Ma bibliothèque', group: 'Le groupe', meetings: 'Club de lecture', stats: 'Statistiques' },
    admin: { meetings: 'Rencontres', blog: 'Blog', catalogue: 'Catalogue', members: 'Membres', discord: 'Discord', leave: 'Quitter' },
    add: 'Ajouter',
    blog: 'Blog',
    userMenu: `Menu${NNBSP}: {{name}}`,
    profile: 'Profil',
    signOut: 'Se déconnecter',
    signOutFailed: 'La déconnexion n’a pas marché. Réessaie.',
  },
  language: {
    // Starts with the code the button shows, so its name holds the visible text (WCAG 2.5.3).
    switcher: `{{code}} (Langue${NNBSP}: {{language}})`,
    // Each language by its own name, whatever the language in use.
    names: { fr: 'Français', en: 'English' },
    notSaved: 'La langue n’a pas été enregistrée. Réessaie.',
  },
  crash: {
    title: 'Quelque chose n’a pas marché',
    description: 'Cette page n’a pas pu s’afficher.',
    retry: 'Réessayer',
  },
  cantReach: {
    title: 'Impossible de joindre Hexbound',
    description: 'Vérifie ta connexion, ou patiente un instant.',
    retry: 'Réessayer',
  },
  notFound: {
    title: 'Page introuvable',
    description: 'Cette adresse ne mène à aucune page.',
    backHome: 'Retour à l’accueil',
  },
} as const;

export const en = {
  appName: 'Hexbound',
  loading: 'Loading…',
  retry: 'Try again',
  beside: { list: 'Your list', fullView: 'Full view', back: 'Back' },
  frame: {
    navigation: 'Navigation',
    places: { home: 'Home', library: 'My library', group: 'The group', meetings: 'Book club', stats: 'Stats' },
    admin: { meetings: 'Meetings', blog: 'Blog', catalogue: 'Catalogue', members: 'Members', discord: 'Discord', leave: 'Leave' },
    add: 'Add',
    blog: 'Blog',
    userMenu: 'Menu: {{name}}',
    profile: 'Profile',
    signOut: 'Sign out',
    signOutFailed: 'Signing out failed. Try again.',
  },
  language: {
    switcher: '{{code}} (Language: {{language}})',
    names: { fr: 'Français', en: 'English' },
    notSaved: 'The language wasn’t saved. Try again.',
  },
  crash: {
    title: 'Something went wrong',
    description: 'This page couldn’t be shown.',
    retry: 'Try again',
  },
  cantReach: {
    title: 'Can’t reach Hexbound',
    description: 'Check your connection, or give it a moment.',
    retry: 'Try again',
  },
  notFound: {
    title: 'Page not found',
    description: 'This address doesn’t lead to any page.',
    backHome: 'Back to home',
  },
} as const satisfies TranslationsOf<typeof fr>;
