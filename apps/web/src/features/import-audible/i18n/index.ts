import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The page that imports an Audible export (namespace `importAudible`). */
registerTranslations('importAudible', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    importAudible: typeof fr;
  }
}
