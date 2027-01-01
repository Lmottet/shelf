import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode's Book clubs (namespace `adminClubs`). */
registerTranslations('adminClubs', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminClubs: typeof fr;
  }
}
