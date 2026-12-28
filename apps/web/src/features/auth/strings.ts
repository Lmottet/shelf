import type { TranslationsOf } from '@shelf/shared';

/** The sign-in page (namespace `login`). Nobody is signed in yet, so its French says neither "tu" nor "vous". */
export const fr = {
  intro: 'On se connecte, et on retrouve sa $t(domain:library, lowercase).',
  signInWithGoogle: 'Se connecter avec Google',
  privacy: 'Confidentialité',
  refused: 'La connexion n’a pas marché.',
  googleUnavailable: 'Google ne répond pas pour le moment. Mieux vaut réessayer dans un instant.',
} as const;

export const en = {
  intro: 'Sign in to get to your $t(domain:library, lowercase).',
  signInWithGoogle: 'Sign in with Google',
  privacy: 'Privacy',
  refused: 'We couldn’t sign you in.',
  googleUnavailable: 'Google is unavailable right now. Try again in a moment.',
} as const satisfies TranslationsOf<typeof fr>;
