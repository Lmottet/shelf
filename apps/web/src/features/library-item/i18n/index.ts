import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** What a Library Item says and offers, wherever it shows (namespace `libraryItem`). */
registerTranslations('libraryItem', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    libraryItem: typeof fr;
  }
}
