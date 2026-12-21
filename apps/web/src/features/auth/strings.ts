import type { TranslationsOf } from '@shelf/shared';

/** The sign-in page (namespace `login`). */
export const fr = {
  intro: 'Connectez-vous pour retrouver votre $t(domain:library, lowercase).',
  signInWithGoogle: 'Se connecter avec Google',
  refused: 'Nous n’avons pas pu vous connecter.',
  googleUnavailable: 'Google est indisponible pour le moment. Réessayez dans quelques instants.',
} as const;

export const en = {
  intro: 'Sign in to get to your $t(domain:library).',
  signInWithGoogle: 'Sign in with Google',
  refused: 'We couldn’t sign you in.',
  googleUnavailable: 'Google is unavailable right now. Try again in a moment.',
} as const satisfies TranslationsOf<typeof fr>;
