import '@/features/edition-fields/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The two pages that add a book (namespace `addBook`). */
registerTranslations('addBook', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    addBook: typeof fr;
  }
}
