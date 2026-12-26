import type { TranslationsOf } from '@shelf/shared';

/** The sign-in page (namespace `login`). Nobody is signed in yet, so its French says neither "tu" nor "vous". */
export const fr = {
  intro: 'Se connecter pour retrouver sa $t(domain:library, lowercase).',
  signInWithGoogle: 'Se connecter avec Google',
  refused: 'La connexion n’a pas abouti.',
  googleUnavailable: 'Google est indisponible pour le moment. Merci de réessayer dans quelques instants.',
} as const;

export const en = {
  intro: 'Sign in to get to your $t(domain:library, lowercase).',
  signInWithGoogle: 'Sign in with Google',
  refused: 'We couldn’t sign you in.',
  googleUnavailable: 'Google is unavailable right now. Try again in a moment.',
} as const satisfies TranslationsOf<typeof fr>;
