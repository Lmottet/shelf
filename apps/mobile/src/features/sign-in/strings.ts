import type { TranslationsOf } from '@shelf/shared';

/** The sign-in screen (namespace `signIn`). Nobody is signed in yet, so its French says neither "tu" nor "vous". French is the reference: `en` has exactly its keys. */
export const fr = {
  title: 'Hexbound',
  tagline: 'Toute sa bibliothèque dans la poche.',
  signIn: 'Se connecter avec Google',
  signingIn: 'Connexion…',
  error: {
    refused: 'Ce compte Google n’est pas invité sur Hexbound. Il faut demander une invitation à un administrateur, ou prendre un autre compte.',
    unavailable: 'Google ou Hexbound ne répond pas pour le moment. Mieux vaut réessayer plus tard.',
    failed: 'La connexion n’a pas marché. Il faut réessayer.',
  },
  notice: {
    sessionEnded: 'La session est terminée. Il faut se reconnecter pour continuer.',
  },
} as const;

export const en = {
  title: 'Hexbound',
  tagline: 'Your library, on your phone.',
  signIn: 'Sign in with Google',
  signingIn: 'Signing in…',
  error: {
    refused: 'This Google account has no invitation to Hexbound. Ask an admin to invite it, or pick another account.',
    unavailable: 'Google or Hexbound can’t be reached right now. Try again later.',
    failed: 'Sign-in didn’t work. Please try again.',
  },
  notice: {
    sessionEnded: 'Your session has ended. Sign in again to continue.',
  },
} as const satisfies TranslationsOf<typeof fr>;
