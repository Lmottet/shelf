import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The sign-in screen (namespace `signIn`). Nobody is signed in yet, so its French says neither "tu" nor "vous". French is the reference: `en` has exactly its keys. */
registerTranslations('signIn', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    signIn: typeof fr;
  }
}
