import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/**
 * The privacy page (namespace `privacy`). It is read signed out, so its French says neither "tu"
 * nor "vous". It states what the code stores and sends: change it in the same pull request as that.
 */
registerTranslations('privacy', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    privacy: typeof fr;
  }
}
