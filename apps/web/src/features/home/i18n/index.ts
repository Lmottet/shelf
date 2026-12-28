import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The home page (namespace `home`). */
registerTranslations('home', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    home: typeof fr;
  }
}
