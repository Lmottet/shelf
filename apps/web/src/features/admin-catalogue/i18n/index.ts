import '@/features/edition-fields/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** Admin mode’s Catalogue: books, Authors, Series, Tags and Tag Suggestions (namespace `adminCatalogue`). */
registerTranslations('adminCatalogue', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    adminCatalogue: typeof fr;
  }
}
