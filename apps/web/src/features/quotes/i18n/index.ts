import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** The Quotes page (namespace `quotes`). */
registerTranslations('quotes', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    quotes: typeof fr;
  }
}
