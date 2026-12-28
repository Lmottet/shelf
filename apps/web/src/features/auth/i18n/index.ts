import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The sign-in page (namespace `login`). Nobody is signed in yet, so its French says neither "tu" nor "vous". */
registerTranslations('login', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    login: typeof fr;
  }
}
