import type { TranslationsOf } from '@shelf/shared';

/** The sign-in screen (namespace `signIn`). Nobody is signed in yet, so its French says neither "tu" nor "vous". French is the reference: `en` has exactly its keys. */
export const fr = {
  title: 'Shelf',
  tagline: 'Toute sa bibliothèque, sur son téléphone.',
  signIn: 'Se connecter avec Google',
  signingIn: 'Connexion…',
  error: {
    refused: 'Ce compte Google n’a pas d’invitation à Shelf. Il faut demander une invitation à un administrateur, ou choisir un autre compte.',
    unavailable: 'Google ou Shelf est injoignable pour le moment. Merci de réessayer plus tard.',
    failed: 'La connexion n’a pas abouti. Merci de réessayer.',
  },
  notice: {
    sessionEnded: 'La session a pris fin. Il faut se reconnecter pour continuer.',
  },
} as const;

export const en = {
  title: 'Shelf',
  tagline: 'Your library, on your phone.',
  signIn: 'Sign in with Google',
  signingIn: 'Signing in…',
  error: {
    refused: 'This Google account has no invitation to Shelf. Ask an admin to invite it, or pick another account.',
    unavailable: 'Google or Shelf can’t be reached right now. Try again later.',
    failed: 'Sign-in didn’t work. Please try again.',
  },
  notice: {
    sessionEnded: 'Your session has ended. Sign in again to continue.',
  },
} as const satisfies TranslationsOf<typeof fr>;
