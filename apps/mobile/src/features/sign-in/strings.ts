import type { TranslationsOf } from '@shelf/shared';

/** The sign-in screen (namespace `signIn`). French is the reference: `en` has exactly its keys. */
export const fr = {
  title: 'Shelf',
  tagline: 'Votre Bibliothèque, sur votre téléphone.',
  signIn: 'Se connecter avec Google',
  signingIn: 'Connexion…',
  error: {
    refused: 'Ce compte Google n’a pas d’Invitation à Shelf. Demandez à un Administrateur de l’inviter, ou choisissez un autre compte.',
    unavailable: 'Google ou Shelf est injoignable pour le moment. Réessayez plus tard.',
    failed: 'La connexion n’a pas abouti. Veuillez réessayer.',
  },
  notice: {
    sessionEnded: 'Votre Session a pris fin. Reconnectez-vous pour continuer.',
  },
} as const;

export const en = {
  title: 'Shelf',
  tagline: 'Your Library, on your phone.',
  signIn: 'Sign in with Google',
  signingIn: 'Signing in…',
  error: {
    refused: 'This Google account has no Invitation to Shelf. Ask an Admin to invite it, or pick another account.',
    unavailable: 'Google or Shelf can’t be reached right now. Try again later.',
    failed: 'Sign-in didn’t work. Please try again.',
  },
  notice: {
    sessionEnded: 'Your Session has ended. Sign in again to continue.',
  },
} as const satisfies TranslationsOf<typeof fr>;
