import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The display-name step (namespace `displayName`). Its error messages are shared (`errors:displayName`). */
registerTranslations('displayName', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    displayName: typeof fr;
  }
}
