import '@/features/edition-fields/i18n';

import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The page of a book (namespace `book`). */
registerTranslations('book', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    book: typeof fr;
  }
}
