import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode's Authors and Series: the searches and the page of one (namespace `adminCatalogue`). */
registerTranslations('adminCatalogue', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminCatalogue: typeof fr;
  }
}
