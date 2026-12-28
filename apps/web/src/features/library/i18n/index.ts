import { registerTranslations } from '@/libs/i18n/registry';

import en from './en.json';
import fr from './fr.json';

/** My library, its tabs and the pages that add a book (namespace `library`). */
registerTranslations('library', { fr, en });

declare module '@/libs/i18n/registry' {
  interface Namespaces {
    library: typeof fr;
  }
}
